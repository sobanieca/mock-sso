//! `POST /oidc/introspect` (RFC 7662): whether a token is active, with its
//! claims.

use super::cors;
use crate::http::{Request, Response};
use crate::json::Value;
use crate::store::REFRESH_TOKENS;
use crate::{jwt, object};

pub fn handle(request: &Request) -> Response {
    let token = request.param_value("token").unwrap_or_default();
    let body = if let Ok(mut claims) = jwt::verify(&token) {
        claims.insert("active", true);
        claims.insert("token_type", "Bearer");
        claims
    } else if let Some(grant) = REFRESH_TOKENS.get(&token) {
        object! {
            "active" => true,
            "token_type" => "refresh_token",
            "client_id" => &grant.client_id,
            "sub" => &grant.user.sub,
            "scope" => &grant.scope,
        }
    } else {
        object! { "active" => Value::Bool(false) }
    };
    cors(Response::json(200, body).header("Cache-Control", "no-store"))
}
