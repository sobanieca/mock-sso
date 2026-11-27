//! `GET /ssl/ca.pem`: the certificate authority of `--ssl`, to trust on the
//! machines that call mock-sso.

use crate::context;
use crate::http::{Body, Request, Response};

pub fn handle(_request: &Request) -> Response {
    match &context::get().ssl_ca {
        Some(pem) => Response::new(200, Body::Bytes(pem.as_bytes().to_vec()))
            .header("Content-Type", "application/x-pem-file")
            .header(
                "Content-Disposition",
                "attachment; filename=\"mock-sso-ca.pem\"",
            ),
        None => Response::not_found(),
    }
}
