//! `GET|POST /oidc/authorize`: starts an OpenID Connect sign-in and hands it
//! to the login page.

use super::{error_page, login_page};
use crate::delivery::Delivery;
use crate::http::{Request, Response};
use crate::oidc::{AuthorizeError, OidcRequest};
use crate::store::LoginRequest;

/// A delivery the server can send itself: a redirect, or a form post that the
/// login page submits.
pub fn deliver(delivery: Delivery) -> Response {
    if crate::agent::enabled() {
        return crate::agent::respond(delivery);
    }
    match delivery {
        Delivery::Redirect(url) => Response::redirect(&url),
        Delivery::Post { .. } => {
            let id = crate::random::hex_id();
            crate::store::LOGINS.insert(
                id.clone(),
                LoginRequest::Finished(delivery),
                crate::store::LOGIN_TTL,
            );
            Response::redirect(&format!("/login?request={id}"))
        }
    }
}

pub fn handle(request: &Request) -> Response {
    match OidcRequest::parse(request) {
        Ok(oidc) => login_page(LoginRequest::Oidc(oidc)),
        Err(AuthorizeError::Fatal(message)) => error_page(&message),
        Err(AuthorizeError::Redirect(delivery)) => deliver(delivery),
    }
}
