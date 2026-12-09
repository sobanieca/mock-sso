//! The endpoints, one per file. Each has a `handle(&Request) -> Response`
//! and is routed in `src/app.rs`.

pub mod agent;
pub mod discovery;
pub mod end_session;
pub mod introspect;
pub mod jwks;
pub mod login_complete;
pub mod login_request;
pub mod oidc_authorize;
pub mod oidc_initiate_login;
pub mod playground_acs;
pub mod playground_response;
pub mod revoke;
pub mod saml_idp_initiated;
pub mod saml_metadata;
pub mod saml_sso;
pub mod server_info;
pub mod token;
pub mod ui_app;
pub mod userinfo;
pub mod users;

use crate::http::Response;
use crate::http::url::encode_component;
use crate::object;

pub fn json_error(status: u16, message: impl Into<String>) -> Response {
    Response::json(
        status,
        object! { "ok" => false, "message" => message.into() },
    )
}

/// Endpoints that apps call from the browser (single page apps) answer any
/// origin.
pub fn cors(response: Response) -> Response {
    response
        .header("Access-Control-Allow-Origin", "*")
        .header(
            "Access-Control-Allow-Headers",
            "authorization, content-type",
        )
        .header("Access-Control-Allow-Methods", "GET, POST, OPTIONS")
}

/// A sign-in that cannot go back to the app ends on the error page of the
/// user interface, or with the message in agent mode, which has none.
pub fn error_page(message: &str) -> Response {
    if crate::agent::enabled() {
        return Response::text(400, message);
    }
    Response::redirect(&format!("/error?message={}", encode_component(message)))
}

/// Hands a sign-in to the login page, or answers it in agent mode.
pub fn login_page(login: crate::store::LoginRequest) -> Response {
    if crate::agent::enabled() {
        return crate::agent::answer(login);
    }
    let id = crate::random::hex_id();
    crate::store::LOGINS.insert(id.clone(), login, crate::store::LOGIN_TTL);
    Response::redirect(&format!("/login?request={id}"))
}
