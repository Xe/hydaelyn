use std::fs::{self, File};
use std::io;
use std::path::Path;
use std::time::Duration;

use ureq::tls::{PemItem, RootCerts, TlsConfig, parse_pem};

use crate::{MAX_BYTES, Result};

pub struct Client(ureq::Agent);

impl Client {
    pub fn system() -> Result<Self> {
        Self::with_roots(&fs::read("/etc/ssl/certs/ca-certificates.crt")?)
    }

    fn with_roots(pem: &[u8]) -> Result<Self> {
        let mut roots = Vec::new();
        for item in parse_pem(pem) {
            if let PemItem::Certificate(cert) = item? {
                roots.push(cert);
            }
        }
        if roots.is_empty() {
            return Err("Empty TLS trust store".into());
        }
        let tls = TlsConfig::builder()
            .root_certs(RootCerts::new_with_certs(&roots))
            .build();
        let config = ureq::Agent::config_builder()
            .tls_config(tls)
            .https_only(true)
            .timeout_global(Some(Duration::from_secs(240)))
            .max_redirects(10)
            .build();
        Ok(Self(config.into()))
    }

    pub fn download(&self, url: &str, dest: &Path) -> Result<()> {
        for delay in [1, 2, 0] {
            match self.0.get(url).call() {
                Ok(response) => {
                    if response.status() != 200 {
                        return Err(format!("Unexpected HTTP status {}", response.status()).into());
                    }
                    return save(response.into_body(), dest, MAX_BYTES);
                }
                Err(
                    ureq::Error::Timeout(_)
                    | ureq::Error::Io(_)
                    | ureq::Error::StatusCode(408 | 429 | 500 | 502 | 503 | 504),
                ) if delay > 0 => {
                    std::thread::sleep(Duration::from_secs(delay));
                }
                Err(e) => return Err(e.into()),
            }
        }
        unreachable!()
    }
}

fn save(body: ureq::Body, dest: &Path, limit: u64) -> Result<()> {
    let mut reader = body.into_with_config().limit(limit).reader();
    io::copy(&mut reader, &mut File::create(dest)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_plain_http_and_empty_roots() {
        assert!(Client::with_roots(b"").is_err());
        let client = Client::system().unwrap();
        assert!(matches!(
            client.0.get("http://127.0.0.1/").call(),
            Err(ureq::Error::RequireHttpsOnly(_))
        ));
    }

    #[test]
    fn limits_streams_without_content_length() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("image");
        let body = || ureq::Body::builder().reader(io::Cursor::new(b"1234"));
        save(body(), &path, 4).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"1234");
        assert!(save(body(), &path, 3).is_err());
    }
}
