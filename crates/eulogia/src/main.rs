use serde::Deserialize;
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Service {
    image: String,
    #[serde(default)]
    command: Vec<String>,
    #[serde(default)]
    environment: BTreeMap<String, String>,
    #[serde(default)]
    ports: Vec<Port>,
    #[serde(default)]
    volumes: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Port {
    host: std::num::NonZeroU16,
    guest: std::num::NonZeroU16,
}

fn valid_name(name: &str) -> bool {
    (1..=48).contains(&name.len())
        && name.as_bytes()[0].is_ascii_alphanumeric()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}

fn load(local: &Path, base: &Path, name: &str) -> Result<Service> {
    if name == "conf" || !valid_name(name) {
        return Err("invalid service name".into());
    }
    let file = format!("{name}.hcl");
    let path = local.join(&file);
    let path = match path.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => base.join(file),
        Err(e) => return Err(e.into()),
        Ok(_) => path,
    };
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(hcl::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?)
}

fn runner(name: &str, service: &Service) -> Result<Command> {
    let image = &service.image;
    if !image
        .as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphanumeric)
        || image.contains(char::is_whitespace)
        || image.contains("..")
    {
        return Err("expected an OCI image reference".into());
    }
    let mut cmd = Command::new("/usr/bin/rungvx");
    cmd.args([
        "run",
        "-S",
        &format!("/run/eulogia/{name}/control.sock"),
        "-cache-dir",
        &format!("/var/cache/eulogia/{name}"),
        "-volume-dir",
        &format!("/var/lib/eulogia/{name}"),
    ]);
    for port in &service.ports {
        cmd.arg("-p")
            .arg(format!("127.0.0.1:{}:{}", port.host, port.guest));
    }
    for (key, value) in &service.environment {
        if key.is_empty() || key.contains('=') {
            return Err("invalid environment key".into());
        }
        cmd.arg("-e").arg(format!("{key}={value}"));
    }
    for (volume, dest) in &service.volumes {
        if !valid_name(volume) || !dest.starts_with('/') || dest.contains(':') {
            return Err("expected a named volume and absolute guest path".into());
        }
        cmd.arg("-v").arg(format!("{volume}:{dest}"));
    }
    cmd.arg(image).args(&service.command);
    Ok(cmd)
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let name = args.next().ok_or("expected service name")?;
    let service = load(
        Path::new("/var/lib/eulogia/conf"),
        Path::new("/etc/eulogia"),
        &name,
    )?;
    let mut cmd = runner(&name, &service)?;
    match args.next().as_deref() {
        Some("--check") => Ok(()),
        None => Err(cmd.exec().into()),
        _ => Err("expected --check or no option".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_foreground_command_without_a_shell() {
        let service = hcl::from_str(concat!(
            include_str!("../examples/web.hcl"),
            "\nenvironment = { MESSAGE = \"hello ; $(id)\" }\n"
        ))
        .unwrap();
        let cmd = runner("web", &service).unwrap();
        assert_eq!(cmd.get_program(), "/usr/bin/rungvx");
        assert_eq!(
            cmd.get_args().collect::<Vec<_>>(),
            [
                "run",
                "-S",
                "/run/eulogia/web/control.sock",
                "-cache-dir",
                "/var/cache/eulogia/web",
                "-volume-dir",
                "/var/lib/eulogia/web",
                "-p",
                "127.0.0.1:8080:8080",
                "-e",
                "MESSAGE=hello ; $(id)",
                "-v",
                "site:/www",
                "docker.io/library/busybox:1.37",
                "sh",
                "-c",
                "cd /www && echo hello > index.html && exec httpd -f -p 8080"
            ]
        );
    }

    #[test]
    fn local_file_replaces_confext_and_errors_do_not_fall_back() {
        let local = tempfile::tempdir().unwrap();
        let base = tempfile::tempdir().unwrap();
        fs::write(base.path().join("conf.hcl"), "image = \"base\"").unwrap();
        assert!(load(local.path(), base.path(), "conf").is_err());
        let read = || load(local.path(), base.path(), "web");
        fs::write(base.path().join("web.hcl"), "image = \"base\"").unwrap();
        assert_eq!(read().unwrap().image, "base");
        let file = local.path().join("web.hcl");
        fs::write(&file, "image = \"local\"").unwrap();
        assert_eq!(read().unwrap().image, "local");
        fs::write(file, "image = \"local\"\ntypo = true").unwrap();
        assert!(read().is_err());
    }

    #[test]
    fn rejects_unsafe_inputs() {
        for name in ["", "../x", "-option", "bad.name"] {
            assert!(!valid_name(name));
        }
        for text in [
            "image = \"--privileged\"",
            "image = \"test\"\nvolumes = { \"/etc\" = \"/host\" }",
            "image = \"test\"\nports = [{ host = 0, guest = 80 }]",
        ] {
            assert!(hcl::from_str(text).map_or(true, |s| runner("web", &s).is_err()));
        }
    }
}
