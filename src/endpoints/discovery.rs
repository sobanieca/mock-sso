//! `GET /.well-known/openid-configuration`: the OpenID Provider metadata.

use super::cors;
use crate::http::{Request, Response};
use crate::json::Value;
use crate::{context, object, oidc};

pub fn document() -> crate::json::Object {
    let context = context::get();
    object! {
        "issuer" => context.issuer(),
        "authorization_endpoint" => context.url("/oidc/authorize"),
        "token_endpoint" => context.url("/oidc/token"),
        "userinfo_endpoint" => context.url("/oidc/userinfo"),
        "jwks_uri" => context.url("/oidc/jwks"),
        "end_session_endpoint" => context.url("/oidc/logout"),
        "introspection_endpoint" => context.url("/oidc/introspect"),
        "revocation_endpoint" => context.url("/oidc/revoke"),
        "scopes_supported" => oidc::scopes_json(),
        "response_types_supported" => Value::from(oidc::RESPONSE_TYPES.to_vec()),
        "response_modes_supported" => vec!["query", "fragment", "form_post"],
        "grant_types_supported" => vec!["authorization_code", "implicit", "refresh_token", "client_credentials", "password"],
        "subject_types_supported" => vec!["public"],
        "id_token_signing_alg_values_supported" => vec!["RS256"],
        "token_endpoint_auth_methods_supported" => vec!["client_secret_basic", "client_secret_post", "none"],
        "code_challenge_methods_supported" => vec!["S256", "plain"],
        "claims_supported" => vec!["sub", "iss", "aud", "exp", "iat", "auth_time", "nonce", "email", "email_verified", "name", "given_name", "family_name", "preferred_username"],
        "claims_parameter_supported" => false,
        "request_parameter_supported" => false,
    }
}

pub fn handle(_request: &Request) -> Response {
    cors(Response::json(200, document()))
}
