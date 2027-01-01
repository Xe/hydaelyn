use std::collections::HashSet;
use std::fs::{self, File, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;

use crate::{Result, path_present, run_command, seed::Config};

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(untagged, deny_unknown_fields)]
pub enum Image {
    Url(String),
    Detailed {
        url: String,
        name: Option<String>,
        sha256: Option<String>,
    },
}

impl Image {
    fn url(&self) -> &str {
        match self {
            Self::Url(url) | Self::Detailed { url, .. } => url,
        }
    }

    fn filename(&self) -> String {
        if let Self::Detailed {
            name: Some(name), ..
        } = self
        {
            return if name.ends_with(".raw") {
                name.clone()
            } else {
                format!("{name}.raw")
            };
        }
        self.url()
            .split(['?', '#'])
            .next()
            .unwrap()
            .rsplit('/')
            .next()
            .unwrap()
            .to_owned()
    }

    fn digest(&self) -> Option<&str> {
        match self {
            Self::Detailed { sha256, .. } => sha256.as_deref(),
            Self::Url(_) => None,
        }
    }
}

pub fn validate(images: &[Image]) -> Result<()> {
    let mut names = HashSet::new();
    for image in images {
        let url = image.url();
        let authority = url
            .strip_prefix("https://")
            .and_then(|s| s.split_once('/'))
            .map(|(host, _)| host);
        if authority.is_none_or(|host| host.is_empty() || host.contains('@'))
            || url
                .bytes()
                .any(|c| c.is_ascii_control() || c.is_ascii_whitespace() || c == b'\\')
        {
            return Err("Expected an HTTPS extension URL.".into());
        }
        let file = image.filename();
        if !file.ends_with(".raw")
            || file.len() > 255
            || !file.as_bytes()[0].is_ascii_alphanumeric()
            || !file
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_'))
            || file == "fleet.raw"
            || !names.insert(file)
        {
            return Err("Invalid, reserved or duplicate extension filename.".into());
        }
        if image
            .digest()
            .is_some_and(|d| d.len() != 64 || !d.bytes().all(|c| c.is_ascii_hexdigit()))
        {
            return Err("Expected a 64-digit SHA-256 checksum.".into());
        }
    }
    Ok(())
}

fn download(url: &str, file: &Path) -> Result<()> {
    let status = Command::new("curl")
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
            "--output",
        ])
        .arg(file)
        .arg(url)
        .status()?;
    if !status.success() {
        return Err(format!("Extension download failed: {status}").into());
    }
    Ok(())
}

fn checksum(file: &Path) -> Result<String> {
    let output = Command::new("sha256sum")
        .stdin(File::open(file)?)
        .output()?;
    if !output.status.success() {
        return Err("Cannot calculate extension checksum.".into());
    }
    Ok(String::from_utf8(output.stdout)?[..64].to_owned())
}

fn verify(file: &Path, image: &Image) -> Result<()> {
    if fs::metadata(file)?.len() == 0 {
        return Err("Empty extension image.".into());
    }
    if let Some(digest) = image.digest()
        && !checksum(file)?.eq_ignore_ascii_case(digest)
    {
        return Err(format!("SHA-256 mismatch for {}", image.filename()).into());
    }
    Ok(())
}

// The enrollment unit stages bytes from the FAT volume. Only trusted seed
// data may pin them. Leave installation to the channel transaction so the
// bootstrap and its signed initial policy become visible together.
pub fn select_offline_bootstrap(config: &mut Config, stage: &Path) -> Result<()> {
    let Some(images) = config.confexts.as_mut() else {
        return Ok(());
    };
    if !stage.is_dir() {
        return Ok(());
    }
    let Some(index) = images.iter().position(|image| {
        let name = image.filename();
        name.starts_with("fleet-") && name.ends_with("-updates.raw") && stage.join(name).is_file()
    }) else {
        return Ok(());
    };
    let image = &images[index];
    let digest = image
        .digest()
        .ok_or("Offline bootstrap requires a SHA-256 pin.")?;
    verify(&stage.join(image.filename()), image)?;
    fs::write(stage.join("trusted-pin"), digest.to_ascii_lowercase())?;
    images.remove(index);
    Ok(())
}

pub fn install(config: &Config) -> Result<()> {
    // Share the lock with legacy enrollment and Yeet activation.
    let _lock = if config
        .confexts
        .as_ref()
        .is_some_and(|images| !images.is_empty())
    {
        fs::create_dir_all("/var/lib/hydaelyn/fleet")?;
        let lock = File::options()
            .write(true)
            .create(true)
            .truncate(false)
            .open("/var/lib/hydaelyn/fleet/lock")?;
        lock.lock()?;
        Some(lock)
    } else {
        None
    };
    // PID 1 runs the refresh outside the provisioner's private mount namespace.
    install_once(config, Path::new("/var/lib"), download, |unit| {
        run_command("systemctl", &["reload-or-restart", unit])
    })
}

fn install_once(
    config: &Config,
    root: &Path,
    fetch: impl Fn(&str, &Path) -> Result<()>,
    refresh: impl Fn(&str) -> Result<()>,
) -> Result<()> {
    let marker = root.join("hydaelyn/extensions-provisioned");
    if path_present(&marker)? {
        return Ok(());
    }
    let mut staged = Vec::new();
    let mut units = Vec::new();
    for (images, directory, unit) in [
        (&config.confexts, "confexts", "systemd-confext.service"),
        (&config.sysexts, "extensions", "systemd-sysext.service"),
    ] {
        let Some(images) = images.as_ref().filter(|list| !list.is_empty()) else {
            continue;
        };
        let dir = root.join(directory);
        fs::create_dir_all(&dir)?;
        units.push(unit);
        for image in images {
            let dest = dir.join(image.filename());
            let exists = path_present(&dest)?;
            if exists {
                // A previous boot may have stopped after publishing the file.
                if !dest.symlink_metadata()?.is_file() {
                    return Err(format!("Refusing to replace {}", dest.display()).into());
                }
                if image.digest().is_some() {
                    verify(&dest, image)?;
                    continue;
                }
            }
            let tmp = tempfile::NamedTempFile::new_in(&dir)?;
            fetch(image.url(), tmp.path())?;
            verify(tmp.path(), image)?;
            if exists {
                if checksum(tmp.path())? != checksum(&dest)? {
                    return Err(format!("Refusing to replace {}", dest.display()).into());
                }
                continue;
            }
            tmp.as_file()
                .set_permissions(Permissions::from_mode(0o644))?;
            tmp.as_file().sync_all()?;
            staged.push((tmp, dest));
        }
    }
    let mut installed: Vec<PathBuf> = Vec::new();
    let result = (|| -> Result<()> {
        for (tmp, dest) in staged {
            tmp.persist_noclobber(&dest)?;
            installed.push(dest);
        }
        for unit in &units {
            refresh(unit)?;
        }
        File::create_new(marker)?.sync_all()?;
        Ok(())
    })();
    if result.is_err() && !installed.is_empty() {
        for path in installed {
            fs::remove_file(path)?;
        }
        for unit in units {
            refresh(unit)?;
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seed;
    use std::cell::RefCell;

    const USER: &str = "#cloud-config
confexts:
  - https://example.org/ingressd-updates.raw
sysexts:
  - url: https://example.org/tools_v1.raw
    name: tools
    sha256: ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad
";

    #[test]
    fn offline_bootstrap_requires_an_independent_pin() -> Result<()> {
        let stage = tempfile::tempdir()?;
        let url = "https://example.org/fleet-lab-updates.raw";
        let digest = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let mut config = seed::resolve(
            &format!(
                "version: 1\nconfexts:\n  - url: {url}\n    sha256: {digest}\n  - https://example.org/other.raw"
            ),
            "",
            "",
        )?;
        select_offline_bootstrap(&mut config, stage.path())?;
        assert_eq!(config.confexts.as_ref().unwrap().len(), 2);
        let file = stage.path().join("fleet-lab-updates.raw");
        fs::write(&file, "tampered")?;
        assert!(select_offline_bootstrap(&mut config, stage.path()).is_err());
        let mut unpinned =
            seed::resolve_cloud(&format!("#cloud-config\nconfexts: [{url}]"), || Ok(None))?;
        assert!(select_offline_bootstrap(&mut unpinned, stage.path()).is_err());
        let pin = stage.path().join("trusted-pin");
        assert!(!pin.exists());
        fs::write(file, "abc")?;
        select_offline_bootstrap(&mut config, stage.path())?;
        assert_eq!(fs::read_to_string(pin)?, digest);
        assert_eq!(config.confexts.unwrap()[0].filename(), "other.raw");
        Ok(())
    }

    fn root() -> Result<tempfile::TempDir> {
        let dir = tempfile::tempdir()?;
        fs::create_dir(dir.path().join("hydaelyn"))?;
        Ok(dir)
    }

    #[test]
    fn merges_both_lists_only_once() -> Result<()> {
        let config = seed::resolve_cloud(USER, || Ok(None))?;
        let dir = root()?;
        let root = dir.path();
        let units = RefCell::new(Vec::new());
        install_once(
            &config,
            root,
            |_, path| Ok(fs::write(path, "abc")?),
            |unit| {
                assert!(root.join("confexts/ingressd-updates.raw").is_file());
                assert!(root.join("extensions/tools.raw").is_file());
                units.borrow_mut().push(unit.to_owned());
                Ok(())
            },
        )?;
        assert_eq!(
            *units.borrow(),
            ["systemd-confext.service", "systemd-sysext.service"]
        );
        install_once(
            &config,
            root,
            |_, _| panic!("downloaded twice"),
            |_| panic!("refreshed twice"),
        )
    }

    #[test]
    fn lists_override_vendor_defaults_independently() -> Result<()> {
        let config = seed::resolve("version: 1\nconfexts: []", USER, "")?;
        assert!(config.confexts.unwrap().is_empty());
        assert_eq!(config.sysexts.unwrap().len(), 1);
        Ok(())
    }

    #[test]
    fn rejects_invalid_extensions() {
        for entry in [
            "http://host/a.raw",
            "https://host/fleet.raw",
            "https://host/.raw",
            "{url: https://host/a.raw, name: ../escape}",
            "{url: https://host/a.raw, sha256: bad}",
            "{url: https://host/a.raw, sh256: typo}",
            "https://host/a.raw, https://other/a.raw",
        ] {
            assert!(
                seed::resolve(&format!("#cloud-config\nconfexts: [{entry}]"), "", "").is_err(),
                "{entry}"
            );
        }
    }

    #[test]
    fn failed_verification_or_merge_leaves_no_new_images() -> Result<()> {
        let config = seed::resolve(USER, "", "")?;
        let dir = root()?;
        let root = dir.path();
        assert!(
            install_once(
                &config,
                root,
                |_, path| Ok(fs::write(path, "wrong")?),
                |_| panic!("merged before verification")
            )
            .is_err()
        );
        assert!(!root.join("confexts/ingressd-updates.raw").exists());
        assert!(
            install_once(
                &config,
                root,
                |_, path| Ok(fs::write(path, "abc")?),
                |_| Err("merge failed".into())
            )
            .is_err()
        );
        assert!(!root.join("confexts/ingressd-updates.raw").exists());
        assert!(!root.join("extensions/tools.raw").exists());
        assert!(!root.join("hydaelyn/extensions-provisioned").exists());
        Ok(())
    }

    #[test]
    fn resumes_matching_files_but_preserves_conflicts() -> Result<()> {
        let dir = root()?;
        let root = dir.path();
        fs::create_dir(root.join("confexts"))?;
        let path = root.join("confexts/ingressd-updates.raw");
        fs::write(&path, "original")?;
        let config = seed::resolve(USER, "", "")?;
        assert!(
            install_once(
                &config,
                root,
                |_, path| Ok(fs::write(path, "abc")?),
                |_| Ok(())
            )
            .is_err()
        );
        assert_eq!(fs::read(&path)?, b"original");
        install_once(
            &config,
            root,
            |url, path| {
                Ok(fs::write(
                    path,
                    if url.contains("ingressd") {
                        "original"
                    } else {
                        "abc"
                    },
                )?)
            },
            |_| Ok(()),
        )
    }
}
