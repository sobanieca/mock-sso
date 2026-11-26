//! `GET /api/playground/saml/<id>`: a SAML response the playground received.

use super::json_error;
use crate::http::Response;
use crate::object;
use crate::store::PLAYGROUND_RESPONSES;

pub fn handle(id: &str) -> Response {
    match PLAYGROUND_RESPONSES.get(id) {
        Some(xml) => Response::json(200, object! { "xml" => xml }),
        None => json_error(404, "The SAML response has expired. Sign in again."),
    }
}
