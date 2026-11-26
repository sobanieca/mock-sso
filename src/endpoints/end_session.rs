//! `GET|POST /oidc/logout`: RP-initiated logout. mock-sso keeps no session,
//! so it only sends the browser back.

use crate::delivery::with_query;
use crate::http::{Request, Response};

pub fn handle(request: &Request) -> Response {
    match request.param_value("post_logout_redirect_uri") {
        Some(target) => {
            let state: Vec<(String, String)> = request
                .param_value("state")
                .map(|state| vec![("state".to_string(), state)])
                .unwrap_or_default();
            Response::redirect(&with_query(&target, &state))
        }
        None => Response::redirect("/signed-out"),
    }
}
