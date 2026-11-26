//! `POST /oidc/revoke` (RFC 7009): forgets a refresh token. Access tokens
//! are JWTs and stay valid until they expire.

use super::cors;
use crate::http::{Body, Request, Response};
use crate::store::REFRESH_TOKENS;

pub fn handle(request: &Request) -> Response {
    if let Some(token) = request.param_value("token") {
        REFRESH_TOKENS.remove(&token);
    }
    cors(Response::new(200, Body::Empty))
}
