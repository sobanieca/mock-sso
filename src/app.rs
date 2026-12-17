//! Routing: OpenID Connect, SAML, the API of the user interface, and the
//! user interface as the fallback.

use crate::auth::{self, Admission};
use crate::endpoints::{self, cors};
use crate::http::{Body, Request, Response};

/// Every request: with `--auth`, only one with the secret is answered.
pub fn serve(request: &mut Request) -> Option<Response> {
    let context = crate::context::get();
    let Some(secret) = &context.auth else {
        return Some(handle(request));
    };
    let https = context.base_url.starts_with("https://");
    match auth::admit(request, secret) {
        Admission::Refused => None,
        Admission::Cookie => Some(handle(request)),
        Admission::Path => Some(auth::with_cookie(handle(request), secret, https)),
        Admission::Home => Some(auth::with_cookie(Response::redirect("/"), secret, https)),
    }
}

fn method_not_allowed() -> Response {
    Response::text(405, "Method Not Allowed")
}

pub fn handle(request: &Request) -> Response {
    let method = request.method.as_str();
    let path = request.path.as_str();
    let get = matches!(method, "GET" | "HEAD");
    let get_or_post = get || method == "POST";

    if method == "OPTIONS" {
        return cors(Response::new(204, Body::Empty)).header("Access-Control-Max-Age", "86400");
    }

    if let Some(id) = path.strip_prefix("/api/logins/") {
        return match method {
            "GET" => endpoints::login_request::handle(id),
            "POST" => endpoints::login_complete::handle(request, id),
            _ => method_not_allowed(),
        };
    }
    if path == "/api/agent" {
        return match method {
            "GET" | "HEAD" => endpoints::agent::get(request),
            "PUT" => endpoints::agent::put(request),
            "DELETE" => endpoints::agent::delete(request),
            _ => method_not_allowed(),
        };
    }
    if path == "/api/users" {
        return match method {
            "GET" | "HEAD" => endpoints::users::get(request),
            "PUT" => endpoints::users::put(request),
            _ => method_not_allowed(),
        };
    }
    if let Some(id) = path.strip_prefix("/api/playground/saml/") {
        return if get {
            endpoints::playground_response::handle(id)
        } else {
            method_not_allowed()
        };
    }

    let handler: Option<fn(&Request) -> Response> = match (path, get, get_or_post) {
        ("/.well-known/openid-configuration", true, _) => Some(endpoints::discovery::handle),
        ("/oidc/.well-known/openid-configuration", true, _) => Some(endpoints::discovery::handle),
        ("/oidc/jwks" | "/.well-known/jwks.json", true, _) => Some(endpoints::jwks::handle),
        ("/oidc/authorize", _, true) => Some(endpoints::oidc_authorize::handle),
        ("/oidc/initiate-login", true, _) => Some(endpoints::oidc_initiate_login::handle),
        ("/oidc/userinfo", _, true) => Some(endpoints::userinfo::handle),
        ("/oidc/logout", _, true) => Some(endpoints::end_session::handle),
        ("/saml/metadata", true, _) => Some(endpoints::saml_metadata::handle),
        ("/saml/sso", _, true) => Some(endpoints::saml_sso::handle),
        ("/saml/idp-initiated", true, _) => Some(endpoints::saml_idp_initiated::handle),
        ("/api/info", true, _) => Some(endpoints::server_info::handle),
        _ => None,
    };
    if let Some(handler) = handler {
        return handler(request);
    }
    let post_handler: Option<fn(&Request) -> Response> = match path {
        "/oidc/token" => Some(endpoints::token::handle),
        "/oidc/introspect" => Some(endpoints::introspect::handle),
        "/oidc/revoke" => Some(endpoints::revoke::handle),
        "/playground/saml" => Some(endpoints::playground_acs::handle),
        _ => None,
    };
    match post_handler {
        Some(handler) if method == "POST" => handler(request),
        Some(_) => method_not_allowed(),
        None if get => endpoints::ui_app::handle(request),
        None => Response::not_found(),
    }
}
