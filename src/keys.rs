//! The signing key of the identity provider and its self-signed certificate.
//!
//! The key is made on the first run and kept in `~/.mock-sso/`, so an app
//! that trusts the certificate or the JWKS keeps working after a restart and
//! on every port.

use crate::{base64, der, random, settings, time};
use rsa::pkcs8::{DecodePrivateKey, EncodePrivateKey, EncodePublicKey};
use rsa::sha2::{Digest, Sha256};
use rsa::traits::PublicKeyParts;
use rsa::{PrivateKey, PublicKey};
use std::path::Path;

const KEY_FILE: &str = "signing-key.pem";
const CERTIFICATE_FILE: &str = "certificate.pem";
const KEY_BITS: usize = 2048;
const CERTIFICATE_YEARS: u64 = 20;
const SHA256_WITH_RSA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0b];
const COMMON_NAME: &[u8] = &[0x55, 0x04, 0x03];

pub struct Keys {
    private_key: PrivateKey,
    public_key: PublicKey,
    /// The DER bytes of the certificate.
    pub certificate: Vec<u8>,
    /// The key id of the JWKS, from the SHA-256 of the modulus.
    pub kid: String,
}

fn pem(label: &str, der: &[u8]) -> String {
    let body = base64::encode(der);
    let lines: Vec<&str> = body
        .as_bytes()
        .chunks(64)
        .map(|line| std::str::from_utf8(line).unwrap_or_default())
        .collect();
    format!(
        "-----BEGIN {label}-----\n{}\n-----END {label}-----\n",
        lines.join("\n")
    )
}

fn pem_body(text: &str, label: &str) -> Option<Vec<u8>> {
    let begin = format!("-----BEGIN {label}-----");
    let end = format!("-----END {label}-----");
    let start = text.find(&begin)? + begin.len();
    let stop = text[start..].find(&end)? + start;
    base64::decode(&text[start..stop]).ok()
}

fn name(common_name: &str) -> Vec<u8> {
    der::sequence(&[der::set(&[der::sequence(&[
        der::object_identifier(COMMON_NAME),
        der::utf8_string(common_name),
    ])])])
}

fn asn1_time(seconds: u64) -> Vec<u8> {
    let (tag, text) = time::asn1(seconds);
    der::tagged(tag, text.as_bytes())
}

/// A version 1 certificate: SAML needs the key in a certificate, nothing in
/// it is checked against a chain.
fn self_signed_certificate(private_key: &PrivateKey) -> Result<Vec<u8>, String> {
    let algorithm = der::sequence(&[der::object_identifier(SHA256_WITH_RSA), der::null()]);
    let mut serial = random::bytes(16);
    serial[0] &= 0x7f;
    let now = time::now();
    let not_before = now.saturating_sub(24 * 60 * 60);
    let not_after = now + CERTIFICATE_YEARS * 365 * 24 * 60 * 60;
    let public_key_info = private_key
        .to_public_key()
        .to_public_key_der()
        .map_err(|err| err.to_string())?;
    let to_be_signed = der::sequence(&[
        der::unsigned_integer(&serial),
        algorithm.clone(),
        name("mock-sso"),
        der::sequence(&[asn1_time(not_before), asn1_time(not_after)]),
        name("mock-sso"),
        public_key_info.as_bytes().to_vec(),
    ]);
    let signature = private_key
        .pkcs1v15_sign::<Sha256>(&to_be_signed)
        .map_err(|err| err.to_string())?;
    Ok(der::sequence(&[
        to_be_signed,
        algorithm,
        der::bit_string(&signature),
    ]))
}

fn write_private(path: &Path, content: &str) -> Result<(), String> {
    std::fs::write(path, content).map_err(|err| format!("{}: {err}", path.display()))?;
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
        .map_err(|err| format!("{}: {err}", path.display()))
}

fn generate(dir: &Path) -> Result<(PrivateKey, Vec<u8>), String> {
    let mut rng = getrandom::SysRng;
    let private_key =
        PrivateKey::new(&mut rng, KEY_BITS).map_err(|err| format!("Key generation: {err}"))?;
    let certificate = self_signed_certificate(&private_key)?;
    std::fs::create_dir_all(dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    let key_der = private_key.to_pkcs8_der().map_err(|err| err.to_string())?;
    write_private(&dir.join(KEY_FILE), &pem("PRIVATE KEY", key_der.as_bytes()))?;
    let certificate_path = dir.join(CERTIFICATE_FILE);
    std::fs::write(&certificate_path, pem("CERTIFICATE", &certificate))
        .map_err(|err| format!("{}: {err}", certificate_path.display()))?;
    Ok((private_key, certificate))
}

fn load(dir: &Path) -> Option<(PrivateKey, Vec<u8>)> {
    let key_text = std::fs::read_to_string(dir.join(KEY_FILE)).ok()?;
    let certificate_text = std::fs::read_to_string(dir.join(CERTIFICATE_FILE)).ok()?;
    let private_key = PrivateKey::from_pkcs8_der(&pem_body(&key_text, "PRIVATE KEY")?).ok()?;
    let certificate = pem_body(&certificate_text, "CERTIFICATE")?;
    Some((private_key, certificate))
}

fn strip_leading_zeros(bytes: Vec<u8>) -> Vec<u8> {
    let start = bytes
        .iter()
        .position(|byte| *byte != 0)
        .unwrap_or(bytes.len());
    bytes[start..].to_vec()
}

impl Keys {
    /// Loads the key of the mock-sso folder, or makes and saves a new one.
    pub fn load_or_generate() -> Result<(Keys, bool), String> {
        let dir = settings::data_dir().ok_or("No home directory to keep the signing key in")?;
        let (private_key, certificate, generated) = match load(&dir) {
            Some((private_key, certificate)) => (private_key, certificate, false),
            None => {
                let (private_key, certificate) = generate(&dir)?;
                (private_key, certificate, true)
            }
        };
        Ok((Keys::new(private_key, certificate), generated))
    }

    fn new(private_key: PrivateKey, certificate: Vec<u8>) -> Keys {
        let public_key = private_key.to_public_key();
        let modulus = strip_leading_zeros(public_key.n().to_be_bytes().to_vec());
        let kid = base64::encode_url(&Sha256::digest(&modulus))[..16].to_string();
        Keys {
            private_key,
            public_key,
            certificate,
            kid,
        }
    }

    /// RSASSA-PKCS1-v1_5 with SHA-256 (`RS256`, `rsa-sha256`).
    pub fn sign(&self, message: &[u8]) -> Vec<u8> {
        self.private_key
            .pkcs1v15_sign::<Sha256>(message)
            .expect("signing with a valid key")
    }

    pub fn verify(&self, message: &[u8], signature: &[u8]) -> bool {
        self.public_key
            .pkcs1v15_verify::<Sha256>(message, signature)
            .is_ok()
    }

    pub fn modulus(&self) -> Vec<u8> {
        strip_leading_zeros(self.public_key.n().to_be_bytes().to_vec())
    }

    pub fn exponent(&self) -> Vec<u8> {
        strip_leading_zeros(self.public_key.e().to_be_bytes().to_vec())
    }

    pub fn certificate_base64(&self) -> String {
        base64::encode(&self.certificate)
    }

    pub fn certificate_pem(&self) -> String {
        pem("CERTIFICATE", &self.certificate)
    }

    pub fn public_key_pem(&self) -> String {
        self.public_key
            .to_public_key_der()
            .map(|document| pem("PUBLIC KEY", document.as_bytes()))
            .unwrap_or_default()
    }
}

/// `AB:CD:...` - how most apps ask for a certificate fingerprint.
pub fn fingerprint(digest: &[u8]) -> String {
    digest
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_pem() {
        let text = pem("CERTIFICATE", &[1, 2, 3]);
        assert_eq!(
            text,
            "-----BEGIN CERTIFICATE-----\nAQID\n-----END CERTIFICATE-----\n"
        );
        assert_eq!(pem_body(&text, "CERTIFICATE").unwrap(), [1, 2, 3]);
        assert_eq!(fingerprint(&[0xab, 0x01]), "AB:01");
    }
}
