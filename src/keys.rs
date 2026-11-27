//! The signing key of the identity provider and its self-signed certificate.
//!
//! The key is made on the first run and kept in `~/.mock-sso/`, so an app
//! that trusts the certificate or the JWKS keeps working after a restart and
//! on every port.

use crate::base64;
use crate::certificate::{Certificate, pem, pem_body, write, write_private};
use crate::settings;
use rsa::pkcs8::{DecodePrivateKey, EncodePrivateKey, EncodePublicKey};
use rsa::sha2::{Digest, Sha256};
use rsa::traits::PublicKeyParts;
use rsa::{PrivateKey, PublicKey};
use std::path::Path;

const KEY_FILE: &str = "signing-key.pem";
const CERTIFICATE_FILE: &str = "certificate.pem";
const KEY_BITS: usize = 2048;
const CERTIFICATE_YEARS: u64 = 20;

pub struct Keys {
    private_key: PrivateKey,
    public_key: PublicKey,
    /// The DER bytes of the certificate.
    pub certificate: Vec<u8>,
    /// The key id of the JWKS, from the SHA-256 of the modulus.
    pub kid: String,
}

/// A version 1 certificate: SAML needs the key in a certificate, nothing in
/// it is checked against a chain.
fn self_signed_certificate(private_key: &PrivateKey) -> Result<Vec<u8>, String> {
    Certificate {
        issuer: "mock-sso",
        subject: "mock-sso",
        subject_key: private_key,
        days: CERTIFICATE_YEARS * 365,
        extensions: Vec::new(),
    }
    .sign(private_key)
}

fn generate(dir: &Path) -> Result<(PrivateKey, Vec<u8>), String> {
    let mut rng = getrandom::SysRng;
    let private_key =
        PrivateKey::new(&mut rng, KEY_BITS).map_err(|err| format!("Key generation: {err}"))?;
    let certificate = self_signed_certificate(&private_key)?;
    std::fs::create_dir_all(dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    let key_der = private_key.to_pkcs8_der().map_err(|err| err.to_string())?;
    write_private(&dir.join(KEY_FILE), &pem("PRIVATE KEY", key_der.as_bytes()))?;
    write(
        &dir.join(CERTIFICATE_FILE),
        &pem("CERTIFICATE", &certificate),
    )?;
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
    fn formats_fingerprints() {
        assert_eq!(fingerprint(&[0xab, 0x01]), "AB:01");
    }
}
