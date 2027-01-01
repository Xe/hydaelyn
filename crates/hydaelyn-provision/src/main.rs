mod cloud;
mod extensions;
mod seed;

use std::error::Error;
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::thread;
use std::time::{Duration, Instant};

const MOUNTPOINT: &str = "/run/hydaelyn-provision";
const FLEET_URL: &str = "/var/lib/hydaelyn/fleet-seed-url";
const ACTIVE_FLEET: &str = "/var/lib/confexts/fleet.raw";
const MAX_FILE_SIZE: u64 = 1024 * 1024;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

struct Medium {
    device: String,
    filesystem: String,
}

fn main() -> ExitCode {
    report(
        provision(),
        Path::new("/dev/kmsg"),
        Path::new("/dev/console"),
    )
}

#[derive(Debug)]
enum Outcome {
    Applied,
    NoData,
}

fn report(result: Result<Outcome>, kernel: &Path, console: &Path) -> ExitCode {
    let (priority, message, code) = match result {
        Ok(Outcome::Applied) => (6, "Provisioning complete.", ExitCode::SUCCESS),
        Ok(Outcome::NoData) => (6, "No provisioning data found.", ExitCode::SUCCESS),
        Err(error) => {
            eprintln!("Provisioning failed: {error}");
            (
                3,
                "Provisioning failed. See journal for details.",
                ExitCode::FAILURE,
            )
        }
    };
    let line = format!("hydaelyn-provision: {message}\n");
    for (path, text) in [(kernel, format!("<{priority}>{line}")), (console, line)] {
        if let Ok(mut device) = OpenOptions::new().write(true).open(path) {
            let _ = device.write_all(text.as_bytes());
        }
    }
    code
}

#[test]
fn status_is_best_effort_and_omits_error_details() {
    let kernel = tempfile::NamedTempFile::new().unwrap();
    let console = tempfile::NamedTempFile::new().unwrap();
    assert_eq!(
        report(Err("secret".into()), kernel.path(), console.path()),
        ExitCode::FAILURE
    );
    let line = "hydaelyn-provision: Provisioning failed. See journal for details.\n";
    assert_eq!(
        fs::read_to_string(kernel.path()).unwrap(),
        format!("<3>{line}")
    );
    assert_eq!(fs::read_to_string(console.path()).unwrap(), line);
    for outcome in [Outcome::NoData, Outcome::Applied] {
        assert_eq!(
            report(Ok(outcome), Path::new("/"), Path::new("/")),
            ExitCode::SUCCESS
        );
    }
}

fn provision() -> Result<Outcome> {
    let cmdline = fs::read_to_string("/proc/cmdline")?;
    let (config, source) = if let Some(medium) = discover_medium()? {
        (read_medium(&medium)?, "CIDATA")
    } else if let Some(provider) = cloud::detect() {
        println!("Reading provisioning data from {}.", provider.name());
        (cloud::fetch(provider)?, provider.name())
    } else {
        println!("No CIDATA seed or supported cloud platform found.");
        return Ok(Outcome::NoData);
    };

    extensions::install(&config)?;
    if let Some(hostname) = config.hostname
        && !kernel_sets_hostname(&cmdline)
    {
        // SAFETY: hostname is a live byte slice for the duration of the syscall.
        let result = unsafe { libc::sethostname(hostname.as_ptr().cast(), hostname.len()) };
        if result != 0 {
            return Err(io::Error::last_os_error().into());
        }
        println!("Applied the hostname from {source}.");
    }
    if let Some(url) = config.fleet_url {
        let installed = install_fleet_url(Path::new(FLEET_URL), Path::new(ACTIVE_FLEET), &url)?;
        if installed {
            println!("Installed the fleet seed URL from {source}.");
        }
    }
    Ok(Outcome::Applied)
}

fn read_medium(medium: &Medium) -> Result<seed::Config> {
    let directory = Path::new(MOUNTPOINT);
    run_command(
        "/usr/bin/mount",
        &[
            "-t",
            &medium.filesystem,
            "-o",
            "ro,nosuid,nodev,noexec",
            "--",
            &medium.device,
            MOUNTPOINT,
        ],
    )?;
    let config = read_seed(directory);
    let unmount = run_command("/usr/bin/umount", &["--", MOUNTPOINT]);
    let config = config?;
    unmount?;
    Ok(config)
}

fn discover_medium() -> Result<Option<Medium>> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let output = Command::new("/usr/bin/lsblk")
            .args([
                "--noheadings",
                "--raw",
                "--paths",
                "--output",
                "PATH,LABEL,FSTYPE",
            ])
            .output()?;
        if !output.status.success() {
            return Err(format!("lsblk failed with {}", output.status).into());
        }
        if let Some(medium) = find_medium(std::str::from_utf8(&output.stdout)?)? {
            return Ok(Some(medium));
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Ok(None);
        }
        thread::sleep(remaining.min(Duration::from_millis(250)));
    }
}

fn find_medium(devices: &str) -> Result<Option<Medium>> {
    let mut matches = devices.lines().filter_map(|line| {
        let (device, fields) = line.split_once(' ')?;
        let (label, filesystem) = fields.split_once(' ')?;
        label
            .eq_ignore_ascii_case("cidata")
            .then_some((device, filesystem))
    });
    let Some((device, filesystem)) = matches.next() else {
        return Ok(None);
    };
    if matches.next().is_some() {
        return Err("More than one CIDATA volume is attached.".into());
    }
    if !matches!(filesystem, "iso9660" | "vfat") {
        return Err("CIDATA must use ISO9660 or VFAT.".into());
    }
    Ok(Some(Medium {
        device: device.to_owned(),
        filesystem: filesystem.to_owned(),
    }))
}

fn run_command(program: &str, args: &[&str]) -> Result<()> {
    let status = Command::new(program).args(args).status()?;
    if !status.success() {
        return Err(format!("{program} failed with {status}").into());
    }
    Ok(())
}

fn read_seed(directory: &Path) -> Result<seed::Config> {
    let user = read_seed_file(directory.join("user-data"))?;
    let vendor = read_seed_file(directory.join("vendor-data"))?;
    let metadata = read_seed_file(directory.join("meta-data"))?;
    seed::resolve(&user, &vendor, &metadata)
}

fn read_seed_file(path: PathBuf) -> Result<String> {
    let file = match OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(&path)
    {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(String::new()),
        Err(error) => return Err(format!("Cannot open {}: {error}", path.display()).into()),
    };
    if !file.metadata()?.is_file() {
        return Err(format!("{} must be a regular file.", path.display()).into());
    }

    let mut bytes = Vec::new();
    file.take(MAX_FILE_SIZE + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE_SIZE {
        return Err(format!("{} exceeds 1 MiB.", path.display()).into());
    }
    String::from_utf8(bytes)
        .map_err(|_| format!("{} must contain UTF-8 text.", path.display()).into())
}

fn kernel_sets_hostname(cmdline: &str) -> bool {
    cmdline.split_ascii_whitespace().any(|argument| {
        argument
            .trim_matches('"')
            .strip_prefix("systemd.hostname=")
            .is_some_and(|value| !value.trim_matches('"').is_empty())
    })
}

fn path_present(path: &Path) -> io::Result<bool> {
    match path.symlink_metadata() {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

fn install_fleet_url(path: &Path, active_fleet: &Path, url: &str) -> Result<bool> {
    if path_present(path)? || path_present(active_fleet)? {
        return Ok(false);
    }
    let directory = path
        .parent()
        .ok_or("Fleet seed path has no parent directory.")?;
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    writeln!(file, "{url}")?;
    file.as_file().sync_all()?;
    match file.persist_noclobber(path) {
        Ok(_) => {
            fs::File::open(directory)?.sync_all()?;
            Ok(true)
        }
        Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => Ok(false),
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    #[test]
    fn matches_only_labeled_media() {
        let devices = "/dev/vda  \n/dev/vda1 HYDAELYN vfat\n/dev/sr0 CiDaTa iso9660\n";
        let medium = find_medium(devices).unwrap().unwrap();
        assert_eq!(medium.device, "/dev/sr0");
        assert_eq!(medium.filesystem, "iso9660");
        assert!(find_medium("/dev/vda  \n").unwrap().is_none());
        assert!(find_medium("/dev/vdb CIDATA ext4\n").is_err());
        assert!(find_medium(&format!("{devices}/dev/vdb CIDATA vfat\n")).is_err());
    }

    #[test]
    fn seed_files_must_be_regular_utf8_and_bounded() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("user-data");
        assert_eq!(read_seed_file(path.clone()).unwrap(), "");
        fs::write(&path, vec![b'x'; MAX_FILE_SIZE as usize + 1]).unwrap();
        assert!(read_seed_file(path.clone()).is_err());
        fs::write(&path, [0xff]).unwrap();
        assert!(read_seed_file(path.clone()).is_err());
        fs::remove_file(&path).unwrap();
        symlink("/etc/passwd", &path).unwrap();
        assert!(read_seed_file(path).is_err());
    }

    #[test]
    fn fleet_seed_is_private_and_never_overwritten() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("fleet-seed-url");
        let active = directory.path().join("fleet.raw");
        let original = "https://example.com/fleets/first";
        assert!(install_fleet_url(&path, &active, original).unwrap());
        assert!(!install_fleet_url(&path, &active, "https://example.com/fleets/second").unwrap());
        assert_eq!(fs::read_to_string(&path).unwrap(), format!("{original}\n"));
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        fs::remove_file(&path).unwrap();
        symlink("staged.raw", &active).unwrap();
        assert!(!install_fleet_url(&path, &active, original).unwrap());
        assert!(!path.exists());
    }

    #[test]
    fn recognizes_explicit_kernel_hostname() {
        assert!(kernel_sets_hostname("ro systemd.hostname=xe-lab-01 quiet"));
        assert!(kernel_sets_hostname(
            "ro \"systemd.hostname=xe-lab-01\" quiet"
        ));
        assert!(!kernel_sets_hostname("ro systemd.hostname= quiet"));
    }
}
