use std::sync::LazyLock;

use regex_lite::Regex;
use serde::{Deserialize, de::DeserializeOwned};

use crate::{Result, extensions::Image};

const FLEET_URL_PATH: &str = "/var/lib/hydaelyn/fleet-seed-url";

static FLEET_URL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\A(?i:https)://[^/?#\s\x00-\x1f\x7f][^\s\x00-\x1f\x7f]*\z")
        .expect("valid fleet URL pattern")
});

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Config {
    pub hostname: Option<String>,
    pub fleet_url: Option<String>,
    pub confexts: Option<Vec<Image>>,
    pub sysexts: Option<Vec<Image>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NativeConfig {
    version: u32,
    hostname: Option<String>,
    fleet_url: Option<String>,
    confexts: Option<Vec<Image>>,
    sysexts: Option<Vec<Image>>,
}

#[derive(Deserialize)]
struct CloudConfig {
    confexts: Option<Vec<Image>>,
    sysexts: Option<Vec<Image>>,
    hostname: Option<String>,
    #[serde(default)]
    write_files: Vec<CloudFile>,
}

#[derive(Deserialize)]
struct CloudFile {
    path: String,
    owner: Option<String>,
    permissions: Option<String>,
    encoding: Option<String>,
    #[serde(default)]
    append: bool,
    content: Option<String>,
}

#[derive(Deserialize)]
struct Metadata {
    #[serde(rename = "local-hostname")]
    hostname: Option<String>,
}

pub fn resolve(user: &str, vendor: &str, metadata: &str) -> Result<Config> {
    let user = parse_config(user).map_err(|error| format!("user-data: {error}"))?;
    let vendor = parse_config(vendor).map_err(|error| format!("vendor-data: {error}"))?;
    let hostname = if metadata.trim().is_empty() {
        None
    } else {
        parse_yaml::<Metadata>(metadata)
            .map_err(|error| format!("meta-data: {error}"))?
            .hostname
    };

    validate(Config {
        hostname: user.hostname.or(vendor.hostname).or(hostname),
        fleet_url: user.fleet_url.or(vendor.fleet_url),
        confexts: user.confexts.or(vendor.confexts),
        sysexts: user.sysexts.or(vendor.sysexts),
    })
}

pub fn resolve_cloud(
    user: &str,
    metadata_hostname: impl FnOnce() -> Result<Option<String>>,
) -> Result<Config> {
    let mut config = parse_config(user).map_err(|error| format!("user-data: {error}"))?;
    if config.hostname.is_none() {
        config.hostname = metadata_hostname()?;
    }
    validate(config)
}

fn validate(config: Config) -> Result<Config> {
    let Config {
        hostname,
        fleet_url,
        ..
    } = &config;
    for images in [&config.confexts, &config.sysexts].into_iter().flatten() {
        crate::extensions::validate(images)?;
    }
    if let Some(hostname) = hostname
        && !valid_hostname(hostname)
    {
        return Err("Invalid provisioning hostname.".into());
    }
    if let Some(url) = fleet_url {
        validate_url(url)?;
    }
    Ok(config)
}

fn parse_yaml<T: DeserializeOwned>(input: &str) -> std::result::Result<T, serde_saphyr::Error> {
    let options = serde_saphyr::options! {
        with_snippet: false,
        budget: serde_saphyr::budget! {
            max_depth: 32,
            max_documents: 1,
            max_events: 20_000,
            max_aliases: 128,
            max_anchors: 128,
        },
    };
    serde_saphyr::from_str_with_options(input, options)
}

fn parse_config(input: &str) -> Result<Config> {
    if input.trim().is_empty() {
        return Ok(Config::default());
    }
    if input.lines().next() == Some("#cloud-config") {
        let body = input.split_once('\n').map_or("", |(_, body)| body);
        if body.trim().is_empty() {
            return Ok(Config::default());
        }
        return parse_cloud_config(body);
    }

    let input: NativeConfig = parse_yaml(input)?;
    if input.version != 1 {
        return Err("Expected native provisioning format version 1.".into());
    }
    if input.hostname.is_none()
        && input.fleet_url.is_none()
        && input.confexts.is_none()
        && input.sysexts.is_none()
    {
        return Err(
            "Set hostname, fleet_url, confexts or sysexts in the native provisioning config."
                .into(),
        );
    }
    Ok(Config {
        hostname: input.hostname,
        fleet_url: input.fleet_url,
        confexts: input.confexts,
        sysexts: input.sysexts,
    })
}

fn parse_cloud_config(input: &str) -> Result<Config> {
    let config: CloudConfig = parse_yaml(input)?;
    let mut entries = config
        .write_files
        .into_iter()
        .filter(|entry| entry.path == FLEET_URL_PATH);

    let fleet_url = if let Some(entry) = entries.next() {
        if entries.next().is_some() {
            return Err("Multiple write_files entries set the fleet seed URL.".into());
        }
        if entry
            .owner
            .as_deref()
            .is_some_and(|owner| owner != "root:root")
            || entry
                .permissions
                .as_deref()
                .is_some_and(|mode| mode != "0600")
            || entry
                .encoding
                .is_some_and(|encoding| !matches!(encoding.as_str(), "text" | "plain"))
            || entry.append
        {
            return Err(
                "Use a plain fleet URL with root:root ownership and 0600 permissions.".into(),
            );
        }
        let content = entry.content.ok_or("Missing fleet seed URL content.")?;
        // YAML block scalars in the documented snippet end in one newline.
        let content = content
            .strip_suffix("\r\n")
            .or_else(|| content.strip_suffix('\n'))
            .unwrap_or(&content);
        Some(content.to_owned())
    } else {
        None
    };

    Ok(Config {
        hostname: config.hostname,
        confexts: config.confexts,
        sysexts: config.sysexts,
        fleet_url,
    })
}

fn validate_url(url: &str) -> Result<()> {
    if !FLEET_URL.is_match(url) {
        return Err("Use a single HTTPS fleet URL.".into());
    }
    Ok(())
}

fn valid_hostname(hostname: &str) -> bool {
    hostname.len() <= 64
        && hostname.split('.').all(|label| {
            label.len() <= 63
                && label.starts_with(|character: char| character.is_ascii_alphanumeric())
                && label.ends_with(|character: char| character.is_ascii_alphanumeric())
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "https://example.com:443/fleets/example";
    const LEGACY: &str = "#cloud-config
hostname: legacy
runcmd:
  - [touch, /tmp/should-never-exist]
write_files:
  - path: /tmp/other
    encoding: gzip
    content: ignored
  - path: /var/lib/hydaelyn/fleet-seed-url
    owner: root:root
    permissions: '0600'
    content: |
      https://example.com:443/fleets/example
";

    #[test]
    fn accepts_the_documented_cloud_config_and_crlf() {
        for input in [LEGACY.to_owned(), LEGACY.replace('\n', "\r\n")] {
            let config = resolve(&input, "", "").unwrap();
            assert_eq!(config.hostname.as_deref(), Some("legacy"));
            assert_eq!(config.fleet_url.as_deref(), Some(URL));
        }
    }

    #[test]
    fn requires_the_marker_at_the_start_of_the_first_line() {
        for prefix in ["\n", " ", "# other comment\n"] {
            assert!(resolve(&format!("{prefix}{LEGACY}"), "", "").is_err());
        }
        let native = format!("# new format\nversion: 1\nfleet_url: {URL}\n");
        assert_eq!(
            resolve(&native, "", "").unwrap().fleet_url.as_deref(),
            Some(URL)
        );
    }

    #[test]
    fn resolves_fields_independently() {
        let vendor = format!("version: 1\nhostname: vendor\nfleet_url: {URL}\n");
        let metadata = "instance-id: vm-1\nlocal-hostname: metadata\n";
        let user = "version: 1\nhostname: user\n";
        let config = resolve(user, &vendor, metadata).unwrap();
        assert_eq!(config.hostname.as_deref(), Some("user"));
        assert_eq!(config.fleet_url.as_deref(), Some(URL));
        assert_eq!(
            resolve("", &vendor, metadata).unwrap().hostname.as_deref(),
            Some("vendor")
        );
        assert_eq!(
            resolve("", "", metadata).unwrap().hostname.as_deref(),
            Some("metadata")
        );
        assert_eq!(resolve("", "", "").unwrap(), Config::default());
    }

    #[test]
    fn accepts_https_urls_without_a_fleet_name() {
        for url in [
            "https://example.com",
            "https://[::1]:8443/",
            "https://example.com/fleets/UPPERCASE",
            "https://example.com/a%20b?query=value#fragment",
        ] {
            let input = format!("version: 1\nfleet_url: '{url}'");
            assert_eq!(
                resolve(&input, "", "").unwrap().fleet_url.as_deref(),
                Some(url)
            );
        }
    }

    #[test]
    fn rejects_invalid_documents_and_values() {
        for input in [
            "version: 2\nhostname: example",
            "version: 1\nname: typo",
            "version: 1",
            "version: 1\nhostname: [broken",
            "version: 1\nhostname: good\n---\nversion: 1\nhostname: extra",
            "version: 1\nhostname: '-bad'",
            "version: 1\nhostname: bad..name",
            "version: 1\nfleet_url: http://example.com/fleets/example",
            "version: 1\nfleet_url: https:///missing-host",
            "version: 1\nfleet_url: https://example.com second",
            "version: 1\nfleet_url: |\n  https://example.com/fleets/example\n  second",
        ] {
            assert!(resolve(input, "", "").is_err(), "accepted {input}");
        }
        let nested = format!(
            "version: 1\nhostname: {}x{}",
            "[".repeat(200),
            "]".repeat(200)
        );
        assert!(resolve(&nested, "", "").is_err());
        assert!(validate_url(&format!("{URL}/")).is_ok());
    }

    #[test]
    fn rejects_duplicate_or_non_plain_legacy_fleet_entries() {
        let duplicate = format!("{LEGACY}  - path: {FLEET_URL_PATH}\n    content: {URL}\n");
        assert!(resolve(&duplicate, "", "").is_err());
        let append = format!("{LEGACY}    append: true\n");
        assert!(resolve(&append, "", "").is_err());
    }
}
