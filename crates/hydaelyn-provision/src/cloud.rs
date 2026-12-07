use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::{MAX_FILE_SIZE, Result, seed};

const ORIGIN: &str = "http://169.254.169.254";
const TOKEN_PATH: &str = "/latest/api/token";
const EC2_USER_DATA: &str = "/latest/user-data";
const EC2_HOSTNAME: &str = "/latest/meta-data/local-hostname";
const VULTR_METADATA: &str = "/v1.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Ec2,
    Vultr,
}

impl Provider {
    pub fn name(self) -> &'static str {
        match self {
            Self::Ec2 => "EC2",
            Self::Vultr => "Vultr",
        }
    }
}

pub fn detect() -> Option<Provider> {
    fn dmi(field: &str) -> String {
        fs::read_to_string(format!("/sys/class/dmi/id/{field}")).unwrap_or_default()
    }

    identify(
        &dmi("sys_vendor"),
        &dmi("board_vendor"),
        &dmi("product_version"),
    )
}

fn identify(system: &str, board: &str, version: &str) -> Option<Provider> {
    let system = system.trim();
    if system == "Vultr" {
        Some(Provider::Vultr)
    } else if system == "Amazon EC2"
        || board.trim() == "Amazon EC2"
        || (system == "Xen" && version.trim_end().ends_with(".amazon"))
    {
        Some(Provider::Ec2)
    } else {
        None
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Request<'a> {
    method: &'static str,
    path: &'static str,
    header: &'a str,
}

struct Response {
    status: u16,
    body: Vec<u8>,
}

impl Response {
    fn text(self, path: &str) -> Result<Option<String>> {
        match self.status {
            200 => String::from_utf8(self.body)
                .map(Some)
                .map_err(|_| format!("Cloud metadata {path} returned invalid UTF-8.").into()),
            404 => Ok(None),
            status => Err(format!("Cloud metadata {path} returned HTTP {status}.").into()),
        }
    }
}

#[derive(Deserialize)]
struct VultrMetadata {
    hostname: Option<String>,
    #[serde(rename = "user-data")]
    user_data: Option<String>,
}

pub fn fetch(provider: Provider) -> Result<seed::Config> {
    // networkd may still be acquiring a lease when the provisioning unit starts.
    let deadline = Instant::now() + Duration::from_secs(25);
    fetch_with(provider, |request| {
        loop {
            let result = request_metadata(ORIGIN, &request);
            let retry = result.as_ref().map_or(true, |response| {
                matches!(response.status, 408 | 429 | 500..=599)
            });
            if !retry || Instant::now() >= deadline {
                return result?.text(request.path);
            }
            thread::sleep(Duration::from_secs(1));
        }
    })
}

fn fetch_with(
    provider: Provider,
    mut request: impl FnMut(Request<'_>) -> Result<Option<String>>,
) -> Result<seed::Config> {
    match provider {
        Provider::Ec2 => {
            let token = request(Request {
                method: "PUT",
                path: TOKEN_PATH,
                header: "X-aws-ec2-metadata-token-ttl-seconds: 60",
            })?
            .ok_or("EC2 did not return an IMDSv2 token.")?;
            let token = token.trim();
            if token.is_empty()
                || token.len() > 4096
                || !token.bytes().all(|byte| byte.is_ascii_graphic())
            {
                return Err("EC2 returned an invalid IMDSv2 token.".into());
            }
            let header = format!("X-aws-ec2-metadata-token: {token}");
            let user_data = request(Request {
                method: "GET",
                path: EC2_USER_DATA,
                header: &header,
            })?;
            seed::resolve_cloud(user_data.as_deref().unwrap_or_default(), || {
                let hostname = request(Request {
                    method: "GET",
                    path: EC2_HOSTNAME,
                    header: &header,
                })?;
                Ok(metadata_hostname(hostname.as_deref()))
            })
        }
        Provider::Vultr => {
            let data = request(Request {
                method: "GET",
                path: VULTR_METADATA,
                header: "Metadata-Token: cloudinit",
            })?
            .ok_or("Vultr did not return instance metadata.")?;
            let data: VultrMetadata = serde_json::from_str(&data)
                .map_err(|_| "Vultr returned invalid instance metadata JSON.")?;
            seed::resolve_cloud(data.user_data.as_deref().unwrap_or_default(), || {
                Ok(metadata_hostname(data.hostname.as_deref()))
            })
        }
    }
}

fn metadata_hostname(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

fn request_metadata(origin: &str, request: &Request<'_>) -> Result<Response> {
    let max_size = MAX_FILE_SIZE.to_string();
    let mut child = Command::new("/usr/bin/curl")
        // Ignore curlrc, proxies and redirects for link-local metadata requests.
        .args([
            "-q",
            "--silent",
            "--noproxy",
            "*",
            "--proto",
            "=http",
            "--connect-timeout",
            "2",
            "--max-time",
            "3",
            "--max-filesize",
            &max_size,
            "--request",
            request.method,
            "--user-agent",
            "Hydaelyn",
            "--header",
            "@-",
            "--write-out",
            "\n%{response_code}",
            "--url",
            &format!("{origin}{}", request.path),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    // Pass the token through stdin so it stays out of the process arguments.
    let mut stdin = child.stdin.take().expect("piped curl stdin");
    let written = writeln!(stdin, "{}", request.header);
    drop(stdin);
    let output = child.wait_with_output()?;
    if !output.status.success() {
        return Err(format!(
            "Cloud metadata request to {} failed with {}.",
            request.path, output.status
        )
        .into());
    }
    written?;
    let separator = output
        .stdout
        .iter()
        .rposition(|byte| *byte == b'\n')
        .ok_or("Cloud metadata response has no HTTP status.")?;
    let (body, status) = output.stdout.split_at(separator);
    if body.len() as u64 > MAX_FILE_SIZE {
        return Err("Cloud metadata response exceeds 1 MiB.".into());
    }
    Ok(Response {
        status: std::str::from_utf8(&status[1..])?.parse()?,
        body: body.to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifies_supported_platforms_only() {
        assert_eq!(identify("Amazon EC2\n", "", ""), Some(Provider::Ec2));
        assert_eq!(
            identify("Amazon.com", "Amazon EC2\n", ""),
            Some(Provider::Ec2)
        );
        assert_eq!(identify("Xen", "", "4.2.amazon"), Some(Provider::Ec2));
        assert_eq!(identify("Vultr\n", "", ""), Some(Provider::Vultr));
        assert_eq!(identify("QEMU", "Proxmox", ""), None);
        assert_eq!(identify("Xen", "", "4.2"), None);
    }

    #[test]
    fn ec2_uses_imdsv2_and_falls_back_to_the_private_hostname() {
        let mut paths = Vec::new();
        let config = fetch_with(Provider::Ec2, |request| {
            paths.push(request.path);
            let (method, header, response) = match request.path {
                TOKEN_PATH => ("PUT", "X-aws-ec2-metadata-token-ttl-seconds: 60", "token=="),
                EC2_USER_DATA => (
                    "GET",
                    "X-aws-ec2-metadata-token: token==",
                    "version: 1\nfleet_url: https://example.com/fleets/team",
                ),
                EC2_HOSTNAME => (
                    "GET",
                    "X-aws-ec2-metadata-token: token==",
                    "ip-10-0-0-1.ec2.internal\n",
                ),
                path => panic!("unexpected request {path}"),
            };
            assert_eq!((request.method, request.header), (method, header));
            Ok(Some(response.into()))
        })
        .unwrap();
        assert_eq!(paths, [TOKEN_PATH, EC2_USER_DATA, EC2_HOSTNAME]);
        assert_eq!(config.hostname.as_deref(), Some("ip-10-0-0-1.ec2.internal"));
        assert_eq!(
            config.fleet_url.as_deref(),
            Some("https://example.com/fleets/team")
        );
    }

    #[test]
    fn ec2_requires_a_valid_token_before_fetching_user_data() {
        for invalid in [None, Some(""), Some("token\nX-Other: injected")] {
            assert!(
                fetch_with(Provider::Ec2, |request| {
                    assert_eq!(request.path, TOKEN_PATH);
                    Ok(invalid.map(str::to_owned))
                })
                .is_err()
            );
        }
    }

    #[test]
    fn ec2_uses_the_hostname_from_legacy_user_data_when_supplied() {
        let config = fetch_with(Provider::Ec2, |request| match request.path {
            TOKEN_PATH => Ok(Some("token".into())),
            EC2_USER_DATA => Ok(Some("#cloud-config\nhostname: operator-name\n".into())),
            path => panic!("unexpected request {path}"),
        })
        .unwrap();
        assert_eq!(config.hostname.as_deref(), Some("operator-name"));
    }

    #[test]
    fn ec2_can_supply_a_hostname_without_user_data() {
        let config = fetch_with(Provider::Ec2, |request| match request.path {
            TOKEN_PATH => Ok(Some("token".into())),
            EC2_USER_DATA => Ok(None),
            EC2_HOSTNAME => Ok(Some("ec2-host".into())),
            path => panic!("unexpected request {path}"),
        })
        .unwrap();
        assert_eq!(config.hostname.as_deref(), Some("ec2-host"));
        assert!(config.fleet_url.is_none());
    }

    #[test]
    fn vultr_reads_user_data_and_hostname_from_json() {
        let config = fetch_with(Provider::Vultr, |request| {
            assert_eq!(
                request,
                Request {
                    method: "GET",
                    path: VULTR_METADATA,
                    header: "Metadata-Token: cloudinit",
                }
            );
            Ok(Some(
                r##"{
                "hostname":"vultr-instance",
                "user-data":"version: 1\nfleet_url: https://example.com/fleets/team",
                "vendor-data":"#cloud-config\nhostname: ignored"
            }"##
                .into(),
            ))
        })
        .unwrap();
        assert_eq!(config.hostname.as_deref(), Some("vultr-instance"));
        assert_eq!(
            config.fleet_url.as_deref(),
            Some("https://example.com/fleets/team")
        );
    }

    #[test]
    fn vultr_rejects_invalid_json_or_user_data() {
        for response in [
            "not JSON",
            r##"{"user-data":"#!/bin/sh\necho unsupported"}"##,
        ] {
            assert!(fetch_with(Provider::Vultr, |_| Ok(Some(response.into()))).is_err());
        }
    }
}
