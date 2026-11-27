//! `--ssl`: mock-sso serves HTTPS with a certificate of its own certificate
//! authority.
//!
//! The authority is made on the first `--ssl` run and kept in `~/.mock-sso`,
//! so it is trusted once. The server certificate it signs is kept there too,
//! and made again only when it does not cover a host (a new tunnel address)
//! or is about to expire: the authority stays the same, so nothing has to be
//! trusted again.

use crate::certificate::{self, Certificate, DAY, extension, key_id, pem, pem_body};
use crate::{der, settings, time};
use rsa::PrivateKey;
use rsa::pkcs8::{DecodePrivateKey, EncodePrivateKey};
use rustls::client::WebPkiServerVerifier;
use rustls::client::danger::ServerCertVerifier;
use rustls::crypto::CryptoProvider;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime};
use rustls::{RootCertStore, ServerConfig};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

pub const CA_FILE: &str = "ssl-ca.pem";
const CA_KEY_FILE: &str = "ssl-ca-key.pem";
const CERTIFICATE_FILE: &str = "ssl-certificate.pem";
const KEY_FILE: &str = "ssl-key.pem";
const CA_NAME: &str = "mock-sso CA";
const SERVER_NAME: &str = "mock-sso";
const CA_DAYS: u64 = 20 * 365;
/// Below the 825 days macOS accepts for a server certificate.
const CERTIFICATE_DAYS: u64 = 365;
const RENEW_DAYS: u64 = 30;
const KEY_BITS: usize = 2048;
const LOCAL_HOSTS: [&str; 3] = ["localhost", "127.0.0.1", "::1"];

const BASIC_CONSTRAINTS: &[u8] = &[0x55, 0x1d, 0x13];
const KEY_USAGE: &[u8] = &[0x55, 0x1d, 0x0f];
const EXTENDED_KEY_USAGE: &[u8] = &[0x55, 0x1d, 0x25];
const SUBJECT_ALT_NAME: &[u8] = &[0x55, 0x1d, 0x11];
const SUBJECT_KEY_ID: &[u8] = &[0x55, 0x1d, 0x0e];
const AUTHORITY_KEY_ID: &[u8] = &[0x55, 0x1d, 0x23];
const SERVER_AUTH: &[u8] = &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x01];

pub struct Ssl {
    pub config: Arc<ServerConfig>,
    pub ca_path: PathBuf,
    pub ca_pem: String,
    pub made_ca: bool,
}

/// The host of a URL: `https://[::1]:8443/x` -> `::1`.
pub fn url_host(url: &str) -> Option<String> {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next()?;
    let authority = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = match authority.strip_prefix('[') {
        Some(bracketed) => bracketed.split(']').next()?,
        None => authority.split(':').next()?,
    };
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

/// The hosts the server certificate covers: localhost, and the tunnel.
pub fn hosts(tunnel: Option<&str>) -> Vec<String> {
    let mut hosts: Vec<String> = LOCAL_HOSTS.iter().map(|host| host.to_string()).collect();
    if let Some(host) = tunnel.and_then(url_host)
        && !hosts.contains(&host)
    {
        hosts.push(host);
    }
    hosts
}

fn provider() -> Arc<CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

fn new_key() -> Result<PrivateKey, String> {
    PrivateKey::new(&mut getrandom::SysRng, KEY_BITS)
        .map_err(|err| format!("Key generation: {err}"))
}

fn load_key(path: &Path) -> Option<PrivateKey> {
    let text = std::fs::read_to_string(path).ok()?;
    PrivateKey::from_pkcs8_der(&pem_body(&text, "PRIVATE KEY")?).ok()
}

fn save_key(path: &Path, key: &PrivateKey) -> Result<(), String> {
    let der = key.to_pkcs8_der().map_err(|err| err.to_string())?;
    certificate::write_private(path, &pem("PRIVATE KEY", der.as_bytes()))
}

fn load_certificate(path: &Path) -> Option<Vec<u8>> {
    pem_body(&std::fs::read_to_string(path).ok()?, "CERTIFICATE")
}

fn authority_certificate(key: &PrivateKey) -> Result<Vec<u8>, String> {
    Certificate {
        issuer: CA_NAME,
        subject: CA_NAME,
        subject_key: key,
        days: CA_DAYS,
        extensions: vec![
            extension(
                BASIC_CONSTRAINTS,
                true,
                der::sequence(&[der::boolean(true), der::unsigned_integer(&[0])]),
            ),
            extension(KEY_USAGE, true, der::tagged(0x03, &[0x01, 0x06])),
            extension(SUBJECT_KEY_ID, false, der::octet_string(&key_id(key)?)),
        ],
    }
    .sign(key)
}

fn alt_name(host: &str) -> Vec<u8> {
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => der::tagged(0x87, &ip.octets()),
        Ok(IpAddr::V6(ip)) => der::tagged(0x87, &ip.octets()),
        Err(_) => der::tagged(0x82, host.as_bytes()),
    }
}

fn server_certificate(
    key: &PrivateKey,
    ca_key: &PrivateKey,
    hosts: &[String],
) -> Result<Vec<u8>, String> {
    let alt_names: Vec<Vec<u8>> = hosts.iter().map(|host| alt_name(host)).collect();
    Certificate {
        issuer: CA_NAME,
        subject: SERVER_NAME,
        subject_key: key,
        days: CERTIFICATE_DAYS,
        extensions: vec![
            extension(BASIC_CONSTRAINTS, true, der::sequence(&[])),
            extension(KEY_USAGE, true, der::tagged(0x03, &[0x05, 0xa0])),
            extension(
                EXTENDED_KEY_USAGE,
                false,
                der::sequence(&[der::object_identifier(SERVER_AUTH)]),
            ),
            extension(SUBJECT_ALT_NAME, false, der::sequence(&alt_names)),
            extension(SUBJECT_KEY_ID, false, der::octet_string(&key_id(key)?)),
            extension(
                AUTHORITY_KEY_ID,
                false,
                der::sequence(&[der::tagged(0x80, &key_id(ca_key)?)]),
            ),
        ],
    }
    .sign(ca_key)
}

/// Whether a client that trusts the authority accepts the certificate for
/// every host, now and `RENEW_DAYS` from now.
fn is_trusted_for(ca: &[u8], certificate: &[u8], hosts: &[String]) -> bool {
    let mut roots = RootCertStore::empty();
    if roots.add(CertificateDer::from(ca.to_vec())).is_err() {
        return false;
    }
    let Ok(verifier) =
        WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider()).build()
    else {
        return false;
    };
    let certificate = CertificateDer::from(certificate.to_vec());
    let at = |seconds| UnixTime::since_unix_epoch(Duration::from_secs(seconds));
    let now = time::now();
    hosts.iter().all(|host| {
        let Ok(name) = ServerName::try_from(host.as_str()) else {
            return false;
        };
        [now, now + RENEW_DAYS * DAY].into_iter().all(|moment| {
            verifier
                .verify_server_cert(&certificate, &[], &name, &[], at(moment))
                .is_ok()
        })
    })
}

fn config(certificate: Vec<u8>, key: &PrivateKey) -> Result<Arc<ServerConfig>, String> {
    let key_der = key.to_pkcs8_der().map_err(|err| err.to_string())?;
    let mut config = ServerConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .and_then(|builder| {
            builder.with_no_client_auth().with_single_cert(
                vec![CertificateDer::from(certificate)],
                PrivateKeyDer::Pkcs8(key_der.as_bytes().to_vec().into()),
            )
        })
        .map_err(|err| format!("SSL: {err}"))?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(Arc::new(config))
}

/// Loads the authority and the server certificate of the mock-sso folder,
/// and makes what is missing or does not cover the hosts.
pub fn load_or_generate(hosts: &[String]) -> Result<Ssl, String> {
    let dir = settings::data_dir().ok_or("No home directory to keep the SSL certificate in")?;
    load_or_generate_in(&dir, hosts)
}

fn load_or_generate_in(dir: &Path, hosts: &[String]) -> Result<Ssl, String> {
    std::fs::create_dir_all(dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    let ca_path = dir.join(CA_FILE);
    let stored_ca = load_key(&dir.join(CA_KEY_FILE)).zip(load_certificate(&ca_path));
    let made_ca = stored_ca.is_none();
    let (ca_key, ca) = match stored_ca {
        Some(stored) => stored,
        None => {
            let key = new_key()?;
            let ca = authority_certificate(&key)?;
            save_key(&dir.join(CA_KEY_FILE), &key)?;
            certificate::write(&ca_path, &pem("CERTIFICATE", &ca))?;
            (key, ca)
        }
    };

    let key_path = dir.join(KEY_FILE);
    let certificate_path = dir.join(CERTIFICATE_FILE);
    let stored_key = load_key(&key_path);
    let stored = stored_key.clone().zip(
        load_certificate(&certificate_path)
            .filter(|certificate| is_trusted_for(&ca, certificate, hosts)),
    );
    let (key, certificate) = match stored {
        Some(stored) => stored,
        None => {
            let key = match stored_key {
                Some(key) => key,
                None => {
                    let key = new_key()?;
                    save_key(&key_path, &key)?;
                    key
                }
            };
            let certificate = server_certificate(&key, &ca_key, hosts)?;
            certificate::write(&certificate_path, &pem("CERTIFICATE", &certificate))?;
            (key, certificate)
        }
    };

    Ok(Ssl {
        config: config(certificate, &key)?,
        ca_path,
        ca_pem: pem("CERTIFICATE", &ca),
        made_ca,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_host_of_a_url() {
        assert_eq!(
            url_host("https://1.2.3.4:30185").as_deref(),
            Some("1.2.3.4")
        );
        assert_eq!(
            url_host("https://Abc.Example.com/x").as_deref(),
            Some("abc.example.com")
        );
        assert_eq!(url_host("https://[::1]:8443/x").as_deref(), Some("::1"));
        assert_eq!(hosts(None), ["localhost", "127.0.0.1", "::1"]);
        assert_eq!(hosts(Some("https://1.2.3.4:30185"))[3], "1.2.3.4");
    }

    #[test]
    fn keeps_the_authority_and_covers_new_hosts() {
        let dir = std::env::temp_dir().join(format!("mock-sso-ssl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let local = hosts(None);
        let first = load_or_generate_in(&dir, &local).unwrap();
        assert!(first.made_ca);
        let certificate = std::fs::read(dir.join(CERTIFICATE_FILE)).unwrap();
        let ca = load_certificate(&dir.join(CA_FILE)).unwrap();
        let served = load_certificate(&dir.join(CERTIFICATE_FILE)).unwrap();
        assert!(is_trusted_for(&ca, &served, &local));
        assert!(!is_trusted_for(&ca, &served, &["1.2.3.4".to_string()]));

        let again = load_or_generate_in(&dir, &local).unwrap();
        assert!(!again.made_ca);
        assert_eq!(
            std::fs::read(dir.join(CERTIFICATE_FILE)).unwrap(),
            certificate
        );

        let tunnel = hosts(Some("https://1.2.3.4:30185"));
        let moved = load_or_generate_in(&dir, &tunnel).unwrap();
        assert!(!moved.made_ca);
        assert_eq!(moved.ca_pem, first.ca_pem);
        let served = load_certificate(&dir.join(CERTIFICATE_FILE)).unwrap();
        assert!(is_trusted_for(&ca, &served, &tunnel));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
