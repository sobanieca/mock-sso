//! `GET|POST /saml/sso`: an `AuthnRequest` over the Redirect or the POST
//! binding, handed to the login page.

use super::{error_page, login_page};
use crate::http::{Request, Response};
use crate::saml::SamlRequest;
use crate::store::LoginRequest;

pub fn handle(request: &Request) -> Response {
    match SamlRequest::parse(request) {
        Ok(saml) => login_page(LoginRequest::Saml(saml)),
        Err(message) => error_page(&message),
    }
}
