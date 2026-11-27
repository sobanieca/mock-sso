//! PEM files and the X.509 certificates mock-sso makes: the certificate of the
//! signing key, and the certificate authority and server certificate of
//! `--ssl`.

use crate::{base64, der, random, time};
use rsa::PrivateKey;
use rsa::pkcs8::EncodePublicKey;
use rsa::sha2::Sha256;
use sha1::{Digest, Sha1};
use std::path::Path;

const SHA256_WITH_RSA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0b];
const COMMON_NAME: &[u8] = &[0x55, 0x04, 0x03];
pub const DAY: u64 = 24 * 60 * 60;

pub fn pem(label: &str, der: &[u8]) -> String {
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

pub fn pem_body(text: &str, label: &str) -> Option<Vec<u8>> {
    let begin = format!("-----BEGIN {label}-----");
    let end = format!("-----END {label}-----");
    let start = text.find(&begin)? + begin.len();
    let stop = text[start..].find(&end)? + start;
    base64::decode(&text[start..stop]).ok()
}

/// Writes a file only its owner can read.
pub fn write_private(path: &Path, content: &str) -> Result<(), String> {
    std::fs::write(path, content).map_err(|err| format!("{}: {err}", path.display()))?;
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
        .map_err(|err| format!("{}: {err}", path.display()))
}

pub fn write(path: &Path, content: &str) -> Result<(), String> {
    std::fs::write(path, content).map_err(|err| format!("{}: {err}", path.display()))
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

/// The DER `SubjectPublicKeyInfo` of a key.
pub fn public_key_info(key: &PrivateKey) -> Result<Vec<u8>, String> {
    key.to_public_key()
        .to_public_key_der()
        .map(|document| document.as_bytes().to_vec())
        .map_err(|err| err.to_string())
}

/// The key identifier of the subject and authority key identifier extensions.
pub fn key_id(key: &PrivateKey) -> Result<Vec<u8>, String> {
    Ok(Sha1::digest(public_key_info(key)?).to_vec())
}

/// An extension: its object identifier, whether it is critical, and the DER
/// of its value.
pub fn extension(oid: &[u8], critical: bool, value: Vec<u8>) -> Vec<u8> {
    let mut items = vec![der::object_identifier(oid)];
    if critical {
        items.push(der::boolean(true));
    }
    items.push(der::octet_string(&value));
    der::sequence(&items)
}

pub struct Certificate<'a> {
    pub issuer: &'a str,
    pub subject: &'a str,
    pub subject_key: &'a PrivateKey,
    pub days: u64,
    /// A version 1 certificate when empty, version 3 otherwise.
    pub extensions: Vec<Vec<u8>>,
}

impl Certificate<'_> {
    /// The DER bytes, signed with the key of the issuer.
    pub fn sign(&self, issuer_key: &PrivateKey) -> Result<Vec<u8>, String> {
        let algorithm = der::sequence(&[der::object_identifier(SHA256_WITH_RSA), der::null()]);
        let mut serial = random::bytes(16);
        serial[0] = (serial[0] & 0x7f) | 0x40;
        let now = time::now();
        let mut fields = Vec::new();
        if !self.extensions.is_empty() {
            fields.push(der::tagged(0xa0, &der::unsigned_integer(&[2])));
        }
        fields.extend([
            der::unsigned_integer(&serial),
            algorithm.clone(),
            name(self.issuer),
            der::sequence(&[
                asn1_time(now.saturating_sub(DAY)),
                asn1_time(now + self.days * DAY),
            ]),
            name(self.subject),
            public_key_info(self.subject_key)?,
        ]);
        if !self.extensions.is_empty() {
            fields.push(der::tagged(0xa3, &der::sequence(&self.extensions)));
        }
        let to_be_signed = der::sequence(&fields);
        let signature = issuer_key
            .pkcs1v15_sign::<Sha256>(&to_be_signed)
            .map_err(|err| err.to_string())?;
        Ok(der::sequence(&[
            to_be_signed,
            algorithm,
            der::bit_string(&signature),
        ]))
    }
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
    }
}
