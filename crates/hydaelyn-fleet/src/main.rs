mod transfer;

use std::env;
use std::fs::{self, File};
use std::io::{self, Read};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::Command;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const USAGE: &str = "hydaelyn-fleet status
hydaelyn-fleet migrate (--url HTTPS_URL | --file PATH) --sha256 HEX [--dry-run]
hydaelyn-fleet migrate --bundle DIRECTORY [--sha256 HEX] [--dry-run]
hydaelyn-fleet rollback";
const ACTIVATE: &str = "/usr/lib/yeet/activate-confext";
const CHANNEL: &str = "/var/lib/hydaelyn/fleet/channel";
const LEGACY: &str = "/var/lib/confexts/fleet.raw";
const MAX_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug)]
enum Source {
    Url(String),
    File(PathBuf),
    Bundle(PathBuf),
}

struct Migration {
    source: Source,
    pin: Option<String>,
    dry: bool,
}

fn parse(args: &[String]) -> Result<Migration> {
    let mut source = None;
    let mut pin = None;
    let mut dry = false;
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        if flag == "--dry-run" && !dry {
            dry = true;
            continue;
        }
        let value = args.next().ok_or(USAGE)?;
        match flag.as_str() {
            "--url" if source.is_none() && value.starts_with("https://") => {
                source = Some(Source::Url(value.clone()))
            }
            "--file" if source.is_none() => source = Some(Source::File(value.into())),
            "--bundle" if source.is_none() => source = Some(Source::Bundle(value.into())),
            "--sha256"
                if pin.is_none()
                    && value.len() == 64
                    && value.bytes().all(|b| b.is_ascii_hexdigit()) =>
            {
                pin = Some(value.to_ascii_lowercase())
            }
            _ => return Err(USAGE.into()),
        }
    }
    let source = source.ok_or(USAGE)?;
    if pin.is_none() && !matches!(source, Source::Bundle(_)) {
        return Err("Supply --sha256 from an independent, trusted source".into());
    }
    Ok(Migration { source, pin, dry })
}

fn run(cmd: &mut Command) -> Result<()> {
    let status = cmd.status()?;
    if !status.success() {
        return Err(format!("{cmd:?} failed ({status})").into());
    }
    Ok(())
}

fn download(url: &str, dest: &Path) -> Result<()> {
    run(Command::new("curl")
        .args([
            "--disable",
            "--fail",
            "--silent",
            "--show-error",
            "--globoff",
            "--proto",
            "=https",
            "--location",
            "--retry",
            "2",
            "--max-time",
            "240",
            "--max-filesize",
            &MAX_BYTES.to_string(),
            "--output",
        ])
        .arg(dest)
        .arg("--")
        .arg(url))
}

fn verify(path: &Path, digest: &str) -> Result<()> {
    let file = File::open(path)?;
    if !(1..=MAX_BYTES).contains(&file.metadata()?.len()) {
        return Err("Empty or oversized fleet file".into());
    }
    let hash = Command::new("sha256sum").stdin(file).output()?;
    if !hash.status.success() || hash.stdout.get(..64) != Some(digest.as_bytes()) {
        return Err(format!("SHA256 mismatch for {}", path.display()).into());
    }
    Ok(())
}

fn component() -> Result<String> {
    let old = fs::read_link(LEGACY).map_err(|_| "Expected a legacy fleet.raw symlink")?;
    let name = old
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("Invalid legacy fleet")?;
    let re = regex_lite::Regex::new(r"^fleet_([a-z][a-z0-9.-]*)_v[0-9.]+\.raw$")?;
    let caps = re.captures(name).ok_or("Unsupported legacy fleet name")?;
    Ok(format!("fleet-{}", &caps[1]))
}

// Only the staged, authenticated bootstrap enters this private namespace.
// Return to the host namespace before invoking the activation helper.
fn fetch(image: &Path, component: &str, work: &Path) -> Result<PathBuf> {
    let host = File::open("/proc/self/ns/mnt")?;
    let root = work.join("trusted");
    fs::create_dir(&root)?;
    // SAFETY: single-threaded CLI, no pointers passed to unshare or setns.
    if unsafe { libc::unshare(libc::CLONE_NEWNS) } != 0 {
        return Err(io::Error::last_os_error().into());
    }
    run(Command::new("mount").args(["--make-rprivate", "/"]))?;
    run(Command::new("mount")
        .args(["-t", "erofs", "-o", "loop,ro,nodev,nosuid,noexec"])
        .arg(image)
        .arg(&root))?;
    let result = transfer::fetch(&root, component, work);
    if unsafe { libc::setns(host.as_raw_fd(), libc::CLONE_NEWNS) } != 0 {
        return Err(io::Error::last_os_error().into());
    }
    result
}

fn prepare(options: Migration, component: &str, work: &Path) -> Result<PathBuf> {
    let image = work.join(format!("{component}-updates.raw"));
    match options.source {
        Source::Url(url) => download(&url, &image)?,
        Source::File(path) => {
            let source = File::open(path)?;
            if !source.metadata()?.is_file() {
                return Err("Expected a regular bootstrap file".into());
            }
            io::copy(&mut source.take(MAX_BYTES + 1), &mut File::create(&image)?)?;
        }
        Source::Bundle(path) => {
            let staged = work.join("bundle");
            let mut cmd = Command::new("/usr/bin/hydaelyn-fleet-channel");
            cmd.arg("--verify-bundle").arg(path).arg(&staged);
            if let Some(pin) = options.pin {
                cmd.arg(pin);
            }
            run(&mut cmd)?;
            // The bundle verifier accepts exactly two safe, signed basenames.
            let manifest = fs::read_to_string(staged.join("CHANNEL"))?;
            let name = manifest
                .lines()
                .next()
                .and_then(|line| line.get(66..))
                .ok_or("Missing payload")?;
            return Ok(staged.join(name));
        }
    }
    verify(&image, options.pin.as_deref().ok_or("Missing SHA256")?)?;
    fetch(&image, component, work)
}

fn control(action: &str, unit: &str) -> Result<()> {
    run(Command::new("systemctl").args([action, unit]))
}

// Validate before stopping either updater. The activation helper repeats
// eligibility checks under the fleet lock after any in-flight update ends.
fn cutover(component: &str, payload: Option<&Path>) -> Result<()> {
    let yeet = format!("yeet-sysupdate@{component}");
    let mut timers = Vec::new();
    let result = (|| -> Result<()> {
        for unit in [&yeet[..], "hydaelyn-fleet-update"] {
            let timer = format!("{unit}.timer");
            if Command::new("systemctl")
                .args(["is-active", "--quiet", &timer])
                .status()?
                .success()
            {
                timers.push(timer.clone());
            }
            control("stop", &timer)?;
            control("stop", &format!("{unit}.service"))?;
        }
        let mut cmd = Command::new(ACTIVATE);
        cmd.arg(component);
        match payload {
            Some(path) => cmd.arg("--migrate").arg(path),
            None => cmd.arg("--abort"),
        };
        run(&mut cmd)
    })();
    if let Err(error) = result {
        for timer in timers {
            if let Err(e) = control("start", &timer) {
                eprintln!("Cannot restore {timer}: {e}");
            }
        }
        return Err(error);
    }
    if payload.is_none() {
        control("start", "hydaelyn-fleet-update.timer")?;
    }
    control("start", "hydaelyn-yeet-timers.service")?;
    status()
}

fn status() -> Result<()> {
    if Path::new(CHANNEL).try_exists()? {
        let name = channel()?;
        let state = Path::new("/var/lib/hydaelyn/confexts").join(&name);
        println!("Managed fleet: {name}");
        println!(
            "Committed: {}",
            fs::read_link(state.join("committed"))?.display()
        );
        println!(
            "Legacy rollback: {}",
            if state.join("legacy").exists() && !state.join("previous").is_symlink() {
                "available"
            } else {
                "unavailable"
            }
        );
    } else if Path::new(LEGACY).is_symlink() {
        println!("Legacy fleet: {}", fs::read_link(LEGACY)?.display());
        let name = component()?;
        for path in [
            format!("/var/lib/confexts/{name}-updates.raw"),
            format!("/var/lib/yeet/{name}/current"),
        ] {
            if Path::new(&path).exists() {
                println!("Present: {path}");
            }
        }
    } else {
        println!("No legacy or migrated fleet");
    }
    Ok(())
}

fn channel() -> Result<String> {
    let name = fs::read_to_string(CHANNEL)?;
    let name = name.trim();
    if !regex_lite::Regex::new("^fleet-[a-z][a-z0-9.-]*$")?.is_match(name) {
        return Err("Invalid fleet channel".into());
    }
    Ok(name.to_owned())
}

fn execute(args: &[String]) -> Result<()> {
    match args {
        [cmd] if cmd == "status" => return status(),
        [cmd] if cmd == "--help" || cmd == "-h" => {
            println!("{USAGE}");
            return Ok(());
        }
        [cmd, ..] if cmd == "migrate" || cmd == "rollback" => (),
        _ => return Err(USAGE.into()),
    }
    // SAFETY: geteuid takes no arguments and has no preconditions.
    if unsafe { libc::geteuid() } != 0 {
        return Err("Run this command as root".into());
    }
    if !Path::new(ACTIVATE).is_file() {
        return Err("Upgrade Hydaelyn to a release with confext activation".into());
    }
    let lock = File::create("/run/hydaelyn-fleet-migration.lock")?;
    lock.try_lock()
        .map_err(|_| "Another migration is running")?;
    if args[0] == "rollback" {
        if args.len() != 1 {
            return Err(USAGE.into());
        }
        let name = channel()?;
        run(Command::new(ACTIVATE).args([&name, "--check-abort"]))?;
        return cutover(&name, None);
    }
    let options = parse(&args[1..])?;
    let dry = options.dry;
    let name = component()?;
    let work = tempfile::tempdir_in("/run")?;
    let payload = prepare(options, &name, work.path())?;
    run(Command::new(ACTIVATE)
        .args([&name, "--dry-run"])
        .arg(&payload))?;
    println!(
        "Verified {name} migration to {}",
        payload.file_name().unwrap().to_string_lossy()
    );
    if dry {
        return Ok(());
    }
    cutover(&name, Some(&payload))
}

fn main() {
    if let Err(e) = execute(&env::args().skip(1).collect::<Vec<_>>()) {
        eprintln!("hydaelyn-fleet: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(args: &[&str]) -> Result<Migration> {
        parse(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn online_sources_require_exactly_one_pin_and_one_source() {
        let pin = "AB".repeat(32);
        let args = ["--url", "https://example.org/b.raw", "--sha256", &pin];
        let migration = options(&args).unwrap();
        assert_eq!(migration.pin.unwrap(), pin.to_lowercase());
        assert!(options(&args[..2]).is_err());
        assert!(options(&["--file", "b.raw"]).is_err());
        assert!(options(&["--url", "http://example.org/b.raw", "--sha256", &pin]).is_err());
        assert!(options(&["--bundle", "b", "--file", "b.raw", "--sha256", &pin]).is_err());
        assert!(options(&["--file", "b.raw", "--sha256", &pin, "--sha256", &pin]).is_err());
        assert!(options(&["--bundle", "b", "--sha256", "invalid"]).is_err());
        assert!(options(&["--dry-run", "--bundle", "b"]).unwrap().dry);
    }

    #[test]
    fn bad_local_pin_stops_before_mount() {
        let work = tempfile::tempdir().unwrap();
        let path = work.path().join("image");
        fs::write(&path, b"abc").unwrap();
        verify(
            &path,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        )
        .unwrap();
        let migration = options(&[
            "--file",
            path.to_str().unwrap(),
            "--sha256",
            &"0".repeat(64),
        ])
        .unwrap();
        assert!(
            prepare(migration, "fleet-test", work.path())
                .unwrap_err()
                .to_string()
                .contains("SHA256 mismatch")
        );
        assert!(!work.path().join("trusted").exists());
    }
}
