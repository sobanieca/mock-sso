//! `GET /saml/metadata`: the metadata of the identity provider.

use super::cors;
use crate::http::{Body, Request, Response};
use crate::saml;

pub fn handle(request: &Request) -> Response {
    let response = Response::new(200, Body::Bytes(saml::metadata().into_bytes())).header(
        "Content-Type",
        "application/samlmetadata+xml; charset=utf-8",
    );
    if request.query("download").is_some() {
        return cors(response.header(
            "Content-Disposition",
            "attachment; filename=\"mock-sso-metadata.xml\"",
        ));
    }
    cors(response)
}
