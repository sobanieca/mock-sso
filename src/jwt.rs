//! JSON Web Tokens signed with RS256 by the key of mock-sso.

use crate::json::{self, Object, Value};
use crate::{base64, context, time};

pub fn sign(claims: &Object) -> String {
    let keys = &context::get().keys;
    let header = crate::object! { "alg" => "RS256", "typ" => "JWT", "kid" => &keys.kid };
    let signing_input = format!(
        "{}.{}",
        base64::encode_url(json::stringify(&Value::Object(header)).as_bytes()),
        base64::encode_url(json::stringify(&Value::Object(claims.clone())).as_bytes())
    );
    let signature = keys.sign(signing_input.as_bytes());
    format!("{signing_input}.{}", base64::encode_url(&signature))
}

/// The claims of a token that mock-sso signed and that has not expired.
pub fn verify(token: &str) -> Result<Object, String> {
    let mut parts = token.split('.');
    let (Some(header), Some(payload), Some(signature), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err("The token is not a JWT".to_string());
    };
    let signature = base64::decode(signature).map_err(|_| "The token is not a JWT")?;
    let signing_input = format!("{header}.{payload}");
    if !context::get()
        .keys
        .verify(signing_input.as_bytes(), &signature)
    {
        return Err("The signature of the token is not valid".to_string());
    }
    let payload = base64::decode(payload).map_err(|_| "The token is not a JWT")?;
    let claims = match json::parse(&String::from_utf8_lossy(&payload))? {
        Value::Object(claims) => claims,
        _ => return Err("The token is not a JWT".to_string()),
    };
    match claims.get("exp") {
        Some(Value::Number(exp)) if *exp > time::now() as f64 => Ok(claims),
        _ => Err("The token has expired".to_string()),
    }
}

/// `at_hash` and `c_hash`: the left half of the SHA-256 of the value.
pub fn half_hash(value: &str) -> String {
    use rsa::sha2::{Digest, Sha256};
    let digest = Sha256::digest(value.as_bytes());
    base64::encode_url(&digest[..16])
}
