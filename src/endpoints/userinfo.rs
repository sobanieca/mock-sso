//! `GET|POST /oidc/userinfo`: the claims of the user of an access token.

use super::cors;
use crate::http::{Request, Response};
use crate::{jwt, oidc};

pub fn bearer_token(request: &Request) -> Option<String> {
    request
        .header("authorization")
        .and_then(|value| {
            value
                .strip_prefix("Bearer ")
                .or(value.strip_prefix("bearer "))
        })
        .map(|token| token.trim().to_string())
        .or_else(|| request.param_value("access_token"))
}

pub fn handle(request: &Request) -> Response {
    let Some(token) = bearer_token(request) else {
        return cors(
            oidc::error(
                401,
                "invalid_token",
                "Send the access token as Authorization: Bearer <token>",
            )
            .header("WWW-Authenticate", "Bearer"),
        );
    };
    match jwt::verify(&token) {
        Ok(claims) if claims.get("email").is_some() => {
            cors(Response::json(200, oidc::user_claims(&claims)))
        }
        Ok(_) => cors(oidc::error(
            401,
            "invalid_token",
            "The token has no user (client credentials)",
        )),
        Err(message) => cors(
            oidc::error(401, "invalid_token", &message)
                .header("WWW-Authenticate", "Bearer error=\"invalid_token\""),
        ),
    }
}
