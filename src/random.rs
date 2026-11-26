//! Random identifiers from the operating system.

pub fn bytes(count: usize) -> Vec<u8> {
    let mut buffer = vec![0u8; count];
    getrandom::fill(&mut buffer).expect("the operating system has no random source");
    buffer
}

/// 32 hex digits (128 bits).
pub fn hex_id() -> String {
    bytes(16).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// An unguessable token for codes and refresh tokens (256 bits).
pub fn token() -> String {
    crate::base64::encode_url(&bytes(32))
}

/// A SAML ID: an `xsd:ID` must not start with a digit.
pub fn saml_id() -> String {
    format!("_{}", hex_id())
}
