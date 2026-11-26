//! `GET /oidc/jwks`: the public key that verifies every token.

use super::cors;
use crate::http::{Request, Response};
use crate::json::Value;
use crate::{base64, context, object};

pub fn handle(_request: &Request) -> Response {
    let keys = &context::get().keys;
    let key = object! {
        "kty" => "RSA",
        "use" => "sig",
        "alg" => "RS256",
        "kid" => &keys.kid,
        "n" => base64::encode_url(&keys.modulus()),
        "e" => base64::encode_url(&keys.exponent()),
        "x5c" => vec![keys.certificate_base64()],
    };
    cors(Response::json(
        200,
        object! { "keys" => Value::Array(vec![Value::Object(key)]) },
    ))
}
