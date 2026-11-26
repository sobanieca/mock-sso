//! `GET /saml/idp-initiated?acs=<url>&audience=<entity id>`: a sign-in that
//! starts at the identity provider, with no `AuthnRequest`.

use super::{error_page, login_page};
use crate::http::{Request, Response};
use crate::saml::SamlRequest;
use crate::store::LoginRequest;

pub fn handle(request: &Request) -> Response {
    match SamlRequest::idp_initiated(request) {
        Ok(saml) => login_page(LoginRequest::Saml(saml)),
        Err(message) => error_page(&message),
    }
}
