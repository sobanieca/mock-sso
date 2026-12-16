//! `POST /oidc/token`: codes, refresh tokens, client credentials and the
//! password grant. Any client secret is accepted.

use super::cors;
use crate::base64;
use crate::http::url::decode_form_component;
use crate::http::{Request, Response};
use crate::oidc::{self, Grant, error};
use crate::store::{CODES, REFRESH_TOKENS};
use crate::users::User;
use rsa::sha2::{Digest, Sha256};

/// The client ID from HTTP Basic authentication, else from the form.
fn client_id(request: &Request) -> Option<String> {
    let basic = request
        .header("authorization")
        .and_then(|value| {
            value
                .strip_prefix("Basic ")
                .or(value.strip_prefix("basic "))
        })
        .and_then(|encoded| base64::decode(encoded.trim()).ok())
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .and_then(|pair| {
            pair.split_once(':')
                .map(|(id, _)| decode_form_component(id))
        })
        .filter(|id| !id.is_empty());
    basic.or_else(|| request.param_value("client_id"))
}

fn verify_pkce(grant: &Grant, verifier: Option<String>) -> Result<(), Response> {
    let Some(challenge) = &grant.code_challenge else {
        return Ok(());
    };
    let Some(verifier) = verifier else {
        return Err(error(400, "invalid_grant", "code_verifier is missing"));
    };
    let computed = if grant.code_challenge_method == "S256" {
        base64::encode_url(&Sha256::digest(verifier.as_bytes()))
    } else {
        verifier
    };
    if &computed == challenge {
        Ok(())
    } else {
        Err(error(
            400,
            "invalid_grant",
            "code_verifier does not match the code_challenge",
        ))
    }
}

fn authorization_code(request: &Request) -> Response {
    let Some(code) = request.param_value("code") else {
        return error(400, "invalid_request", "code is missing");
    };
    let Some(grant) = CODES.take(&code) else {
        return error(
            400,
            "invalid_grant",
            "The code is unknown, used or expired (codes live 5 minutes and work once)",
        );
    };
    if let Some(client) = client_id(request).filter(|client| *client != grant.client_id) {
        return error(
            400,
            "invalid_grant",
            &format!(
                "The code was issued to '{}', not to '{client}'",
                grant.client_id
            ),
        );
    }
    let redirect_uri = request.param_value("redirect_uri");
    if redirect_uri.is_some() && redirect_uri != grant.redirect_uri {
        return error(
            400,
            "invalid_grant",
            "redirect_uri differs from the one of the authorization request",
        );
    }
    if let Err(response) = verify_pkce(&grant, request.param_value("code_verifier")) {
        return response;
    }
    match grant.response {
        Some((status, body)) => Response::json(status, body),
        None => Response::json(200, oidc::token_response(&grant, None, true)),
    }
}

fn refresh_token(request: &Request) -> Response {
    let Some(token) = request.param_value("refresh_token") else {
        return error(400, "invalid_request", "refresh_token is missing");
    };
    match REFRESH_TOKENS.get(&token) {
        Some(grant) => Response::json(200, oidc::token_response(&grant, Some(token), false)),
        None => error(
            400,
            "invalid_grant",
            "The refresh token is unknown or was revoked (they are kept until mock-sso restarts)",
        ),
    }
}

fn password(request: &Request) -> Response {
    let Some(username) = request.param_value("username") else {
        return error(400, "invalid_request", "username is missing");
    };
    let listed = crate::context::get()
        .users
        .users()
        .unwrap_or_default()
        .into_iter()
        .find(|user| user.email == username || user.sub == username);
    let user = match listed
        .map(Ok)
        .unwrap_or_else(|| User::from_email(&username))
    {
        Ok(user) => user,
        Err(message) => return error(400, "invalid_request", &message),
    };
    let grant = Grant {
        client_id: client_id(request).unwrap_or_else(|| "mock-sso".to_string()),
        redirect_uri: None,
        user,
        scope: request
            .param_value("scope")
            .unwrap_or_else(|| "openid".to_string()),
        nonce: None,
        code_challenge: None,
        code_challenge_method: "plain".to_string(),
        audience: request.param_value("audience"),
        auth_time: crate::time::now(),
        sid: crate::random::hex_id(),
        response: None,
    };
    Response::json(200, oidc::token_response(&grant, None, false))
}

fn client_credentials(request: &Request) -> Response {
    let Some(client) = client_id(request) else {
        return error(401, "invalid_client", "client_id is missing");
    };
    let scope = request.param_value("scope").unwrap_or_default();
    Response::json(
        200,
        oidc::client_token_response(&client, &scope, request.param_value("audience")),
    )
}

pub fn handle(request: &Request) -> Response {
    let response = match request.param_value("grant_type").as_deref() {
        Some("authorization_code") => authorization_code(request),
        Some("refresh_token") => refresh_token(request),
        Some("client_credentials") => client_credentials(request),
        Some("password") => password(request),
        Some(other) => error(
            400,
            "unsupported_grant_type",
            &format!("grant_type '{other}' is not supported"),
        ),
        None => error(400, "invalid_request", "grant_type is missing"),
    };
    cors(response.header("Cache-Control", "no-store"))
}
