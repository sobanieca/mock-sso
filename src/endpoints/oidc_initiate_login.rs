//! `GET /oidc/initiate-login?initiate_login_uri=<url>`: a sign-in that
//! starts at the identity provider (OpenID Connect Core 1.0, section 4). The
//! browser goes to the login initiation endpoint of the app with `iss`, and
//! `login_hint` and `target_link_uri` when they are given; the app then sends
//! an authorization request.

use super::error_page;
use crate::context;
use crate::delivery::with_query;
use crate::http::{Request, Response};

pub fn handle(request: &Request) -> Response {
    let Some(initiate_login_uri) = request.query_value("initiate_login_uri") else {
        return error_page(
            "Pass the login initiation endpoint of the app as ?initiate_login_uri=<url>",
        );
    };
    if !initiate_login_uri.contains("://") {
        return error_page(&format!(
            "The initiate_login_uri '{initiate_login_uri}' is not an absolute URL"
        ));
    }
    let mut pairs = vec![("iss".to_string(), context::get().issuer().to_string())];
    for name in ["login_hint", "target_link_uri"] {
        if let Some(value) = request.query_value(name) {
            pairs.push((name.to_string(), value));
        }
    }
    Response::redirect(&with_query(&initiate_login_uri, &pairs))
}
