//! OpenID Connect: the authorization request, the grants behind codes and
//! refresh tokens, and the tokens mock-sso issues.
//!
//! Every client ID, secret and redirect URI is accepted: mock-sso has no
//! client registry, an app works as soon as it points at the issuer.

use crate::delivery::{Delivery, with_fragment, with_query};
use crate::http::Request;
use crate::json::{Object, Value};
use crate::store::{self, CODES, REFRESH_TOKENS};
use crate::users::User;
use crate::{context, json, jwt, random, time};

pub const TOKEN_TTL: u64 = 60 * 60;
pub const RESPONSE_TYPES: &[&str] = &[
    "code",
    "id_token",
    "id_token token",
    "code id_token",
    "code token",
    "code id_token token",
    "token",
];
pub const SCOPES: &[&str] = &["openid", "profile", "email", "offline_access"];

#[derive(Clone, Debug)]
pub struct OidcRequest {
    pub client_id: String,
    pub redirect_uri: String,
    pub response_types: Vec<String>,
    pub response_mode: String,
    pub scope: String,
    pub state: Option<String>,
    pub nonce: Option<String>,
    pub code_challenge: Option<String>,
    pub code_challenge_method: String,
    pub audience: Option<String>,
    /// The user the app suggests: the login page selects the user with this
    /// email or `sub`.
    pub login_hint: Option<String>,
}

/// What a code or a refresh token stands for.
#[derive(Clone, Debug)]
pub struct Grant {
    pub client_id: String,
    pub redirect_uri: Option<String>,
    pub user: User,
    pub scope: String,
    pub nonce: Option<String>,
    pub code_challenge: Option<String>,
    pub code_challenge_method: String,
    pub audience: Option<String>,
    pub auth_time: u64,
    pub sid: String,
    /// The status and the body the token endpoint answers for this code,
    /// as the person edited them on the login page.
    pub response: Option<(u16, Object)>,
}

pub enum AuthorizeError {
    /// The request cannot go back to the app: no client or no redirect URI.
    Fatal(String),
    /// Sent back to the redirect URI as `error` and `error_description`.
    Redirect(Delivery),
}

fn has(types: &[String], name: &str) -> bool {
    types.iter().any(|item| item == name)
}

impl OidcRequest {
    pub fn parse(request: &Request) -> Result<OidcRequest, AuthorizeError> {
        let client_id = request
            .param_value("client_id")
            .ok_or_else(|| AuthorizeError::Fatal("The request has no client_id".to_string()))?;
        let redirect_uri = request
            .param_value("redirect_uri")
            .ok_or_else(|| AuthorizeError::Fatal("The request has no redirect_uri".to_string()))?;
        if !redirect_uri.contains("://") {
            return Err(AuthorizeError::Fatal(format!(
                "The redirect_uri '{redirect_uri}' is not an absolute URL"
            )));
        }
        let response_type = request
            .param_value("response_type")
            .unwrap_or_else(|| "code".to_string());
        let mut response_types: Vec<String> = response_type
            .split_whitespace()
            .map(str::to_string)
            .collect();
        response_types.sort();
        let response_mode = request.param_value("response_mode").unwrap_or_else(|| {
            if response_types == ["code"] {
                "query".to_string()
            } else {
                "fragment".to_string()
            }
        });
        let parsed = OidcRequest {
            client_id,
            redirect_uri,
            response_types,
            response_mode,
            scope: request
                .param_value("scope")
                .unwrap_or_else(|| "openid".to_string()),
            state: request.param_value("state"),
            nonce: request.param_value("nonce"),
            code_challenge: request.param_value("code_challenge"),
            code_challenge_method: request
                .param_value("code_challenge_method")
                .unwrap_or_else(|| "plain".to_string()),
            audience: request
                .param_value("audience")
                .or_else(|| request.param_value("resource")),
            login_hint: request.param_value("login_hint"),
        };
        if !["query", "fragment", "form_post"].contains(&parsed.response_mode.as_str()) {
            return Err(parsed.fail(
                "invalid_request",
                &format!("response_mode '{}' is not supported", parsed.response_mode),
            ));
        }
        let known = parsed
            .response_types
            .iter()
            .all(|item| ["code", "id_token", "token"].contains(&item.as_str()));
        if !known || parsed.response_types.is_empty() {
            return Err(parsed.fail(
                "unsupported_response_type",
                &format!("response_type '{response_type}' is not supported"),
            ));
        }
        if !["plain", "S256"].contains(&parsed.code_challenge_method.as_str()) {
            return Err(parsed.fail(
                "invalid_request",
                "code_challenge_method must be S256 or plain",
            ));
        }
        if request.param("prompt").as_deref() == Some("none") {
            return Err(parsed.fail(
                "login_required",
                "mock-sso keeps no session: every sign-in shows the login page",
            ));
        }
        Ok(parsed)
    }

    /// The app this sign-in is for, as the login page shows it.
    pub fn label(&self) -> String {
        self.client_id.clone()
    }

    fn deliver(&self, mut pairs: Vec<(String, String)>) -> Delivery {
        if let Some(state) = &self.state {
            pairs.push(("state".to_string(), state.clone()));
        }
        deliver(&self.redirect_uri, &self.response_mode, pairs)
    }

    fn error_pairs(error: &str, description: &str) -> Vec<(String, String)> {
        let mut pairs = vec![("error".to_string(), error.to_string())];
        if !description.is_empty() {
            pairs.push(("error_description".to_string(), description.to_string()));
        }
        pairs
    }

    fn fail_delivery(&self, error: &str, description: &str) -> Delivery {
        self.deliver(Self::error_pairs(error, description))
    }

    fn fail(&self, error: &str, description: &str) -> AuthorizeError {
        AuthorizeError::Redirect(self.fail_delivery(error, description))
    }

    /// The person cancelled the sign-in on the login page.
    pub fn cancel(&self) -> Delivery {
        self.fail_delivery(
            "access_denied",
            "The sign-in was cancelled on the login page",
        )
    }

    /// An error the person chose on the login page, sent as `error` and
    /// `error_description`.
    pub fn simulate_error(&self, code: &str, message: &str) -> Delivery {
        self.fail_delivery(code, message)
    }

    fn grant(&self, user: User) -> Grant {
        Grant {
            client_id: self.client_id.clone(),
            redirect_uri: Some(self.redirect_uri.clone()),
            user,
            scope: self.scope.clone(),
            nonce: self.nonce.clone(),
            code_challenge: self.code_challenge.clone(),
            code_challenge_method: self.code_challenge_method.clone(),
            audience: self.audience.clone(),
            auth_time: time::now(),
            sid: random::hex_id(),
            response: None,
        }
    }

    /// Signs `user` in: a code, tokens, or both, back to the redirect URI.
    pub fn complete(&self, user: User) -> Delivery {
        let grant = self.grant(user);
        let mut pairs = Vec::new();
        let code = has(&self.response_types, "code").then(random::token);
        if let Some(code) = &code {
            CODES.insert(code.clone(), grant.clone(), store::CODE_TTL);
            pairs.push(("code".to_string(), code.clone()));
        }
        let access_token = has(&self.response_types, "token").then(|| access_token(&grant));
        if let Some(access_token) = &access_token {
            pairs.push(("access_token".to_string(), access_token.clone()));
            pairs.push(("token_type".to_string(), "Bearer".to_string()));
            pairs.push(("expires_in".to_string(), TOKEN_TTL.to_string()));
        }
        if has(&self.response_types, "id_token") {
            let id_token = id_token(&grant, access_token.as_deref(), code.as_deref(), true);
            pairs.push(("id_token".to_string(), id_token));
        }
        if !has(&self.response_types, "code") || has(&self.response_types, "id_token") {
            pairs.push(("session_state".to_string(), grant.sid.clone()));
        }
        self.deliver(pairs)
    }

    fn draft_object(&self, params: Object, token: Option<Object>) -> Object {
        let mut draft = crate::object! {
            "protocol" => "oidc",
            "redirectUri" => &self.redirect_uri,
            "responseMode" => &self.response_mode,
            "params" => params,
        };
        if let Some(token) = token {
            draft.insert("token", token);
        }
        draft
    }

    /// The sign-in of `user` for the person to edit before it is sent: the
    /// parameters of the redirect, with the claims of the tokens in place of
    /// the tokens, and the answer of the token endpoint for the code. The
    /// grant is kept until the edited response is sent.
    pub fn draft(&self, user: User) -> (Grant, Object) {
        let grant = self.grant(user);
        let mut params = Object::new();
        let code = has(&self.response_types, "code");
        if code {
            params.insert("code", random::token());
        }
        if has(&self.response_types, "token") {
            params.insert("access_token", access_claims(&grant));
            params.insert("token_type", "Bearer");
            params.insert("expires_in", TOKEN_TTL.to_string());
        }
        if has(&self.response_types, "id_token") {
            params.insert("id_token", id_claims(&grant, true));
        }
        if !code || has(&self.response_types, "id_token") {
            params.insert("session_state", &grant.sid);
        }
        if let Some(state) = &self.state {
            params.insert("state", state);
        }
        let token = code.then(|| {
            let mut body = crate::object! {
                "access_token" => access_claims(&grant),
                "token_type" => "Bearer",
                "expires_in" => TOKEN_TTL,
                "refresh_token" => random::token(),
                "scope" => &grant.scope,
            };
            if wants_id_token(&grant) {
                body.insert("id_token", id_claims(&grant, true));
            }
            crate::object! { "status" => 200u32, "body" => body }
        });
        let draft = self.draft_object(params, token);
        (grant, draft)
    }

    /// An error for the person to edit before it is sent.
    pub fn error_draft(&self, error: &str, description: &str) -> Object {
        let mut params = Object::new();
        for (name, value) in Self::error_pairs(error, description) {
            params.insert(name, value);
        }
        if let Some(state) = &self.state {
            params.insert("state", state);
        }
        self.draft_object(params, None)
    }
}

fn deliver(redirect_uri: &str, response_mode: &str, pairs: Vec<(String, String)>) -> Delivery {
    match response_mode {
        "form_post" => Delivery::Post {
            action: redirect_uri.to_string(),
            fields: pairs,
        },
        "query" => Delivery::Redirect(with_query(redirect_uri, &pairs)),
        _ => Delivery::Redirect(with_fragment(redirect_uri, &pairs)),
    }
}

/// A token of an edited response: claims are signed, a string is sent as it
/// is. `at_hash` and `c_hash` are added to the claims of an ID token unless
/// they are there.
fn edited_token(
    value: &Value,
    access_token: Option<&str>,
    code: Option<&str>,
) -> Result<String, String> {
    match value {
        Value::Object(claims) => {
            let mut claims = claims.clone();
            if let Some(access_token) = access_token.filter(|_| claims.get("at_hash").is_none()) {
                claims.insert("at_hash", jwt::half_hash(access_token));
            }
            if let Some(code) = code.filter(|_| claims.get("c_hash").is_none()) {
                claims.insert("c_hash", jwt::half_hash(code));
            }
            Ok(jwt::sign(&claims))
        }
        Value::String(token) => Ok(token.clone()),
        _ => Err("A token is an object of claims, or a string sent as it is".to_string()),
    }
}

fn edited_token_response(token: &Object) -> Result<(u16, Object), String> {
    let status = match token.get("status") {
        Some(Value::Number(status)) if (100.0..=599.0).contains(status) => *status as u16,
        _ => {
            return Err("The status of the token response is a number from 100 to 599".to_string());
        }
    };
    let Some(Value::Object(edited)) = token.get("body") else {
        return Err("The body of the token response is a JSON object".to_string());
    };
    let mut body = edited.clone();
    let access_token = match edited.get("access_token") {
        Some(value) => {
            let signed = edited_token(value, None, None)?;
            body.insert("access_token", signed.clone());
            Some(signed)
        }
        None => None,
    };
    if let Some(value) = edited.get("id_token") {
        body.insert(
            "id_token",
            edited_token(value, access_token.as_deref(), None)?,
        );
    }
    Ok((status, body))
}

/// Sends a response the person edited: `{ redirectUri, responseMode, params,
/// token }`. A code in `params` stands for `grant` (the user of the draft)
/// and the token endpoint answers it with the edited `token`; a
/// `refresh_token` of that answer works as a refresh token of `grant`.
pub fn send_edited(edit: &Object, grant: Option<Grant>) -> Result<Delivery, String> {
    let redirect_uri = edit
        .get_str("redirectUri")
        .map(str::trim)
        .filter(|uri| uri.contains("://"))
        .ok_or("The redirect URI is an absolute URL (redirectUri)")?;
    let response_mode = edit.get_str("responseMode").unwrap_or("query");
    if !["query", "fragment", "form_post"].contains(&response_mode) {
        return Err("The response mode is query, fragment or form_post".to_string());
    }
    let Some(Value::Object(params)) = edit.get("params") else {
        return Err("The parameters are a JSON object (params)".to_string());
    };
    let code = params.get_str("code");
    let access_token = match params.get("access_token") {
        Some(value) => Some(edited_token(value, None, None)?),
        None => None,
    };
    let mut pairs = Vec::new();
    for (name, value) in params.iter() {
        let value = match (name.as_str(), value) {
            (_, Value::Null) => continue,
            ("access_token", _) => access_token.clone().unwrap_or_default(),
            ("id_token", value) => edited_token(value, access_token.as_deref(), code)?,
            (_, Value::Object(claims)) => jwt::sign(claims),
            (_, Value::Array(_)) => json::stringify(value),
            (_, value) => value.to_js_string(),
        };
        pairs.push((name.clone(), value));
    }
    if let (Some(code), Some(mut grant)) = (code, grant) {
        if let Some(Value::Object(token)) = edit.get("token") {
            let (status, body) = edited_token_response(token)?;
            if let Some(refresh_token) = body.get_str("refresh_token") {
                REFRESH_TOKENS.insert(refresh_token.to_string(), grant.clone(), store::REFRESH_TTL);
            }
            grant.response = Some((status, body));
        }
        CODES.insert(code.to_string(), grant, store::CODE_TTL);
    }
    Ok(deliver(redirect_uri, response_mode, pairs))
}

fn audience(grant: &Grant) -> String {
    grant
        .audience
        .clone()
        .unwrap_or_else(|| grant.client_id.clone())
}

fn access_claims(grant: &Grant) -> Object {
    let now = time::now();
    let mut claims = crate::object! {
        "iss" => context::get().issuer(),
        "aud" => audience(grant),
        "exp" => now + TOKEN_TTL,
        "iat" => now,
        "nbf" => now,
        "jti" => random::hex_id(),
        "client_id" => &grant.client_id,
        "scope" => &grant.scope,
        "sid" => &grant.sid,
    };
    for (key, value) in grant.user.claims().iter() {
        claims.insert(key.clone(), value.clone());
    }
    claims
}

pub fn access_token(grant: &Grant) -> String {
    jwt::sign(&access_claims(grant))
}

fn id_claims(grant: &Grant, with_nonce: bool) -> Object {
    let now = time::now();
    let mut claims = crate::object! {
        "iss" => context::get().issuer(),
        "aud" => &grant.client_id,
        "exp" => now + TOKEN_TTL,
        "iat" => now,
        "auth_time" => grant.auth_time,
        "azp" => &grant.client_id,
        "sid" => &grant.sid,
        "amr" => vec!["pwd"],
    };
    if let Some(nonce) = grant.nonce.as_ref().filter(|_| with_nonce) {
        claims.insert("nonce", nonce);
    }
    for (key, value) in grant.user.claims().iter() {
        claims.insert(key.clone(), value.clone());
    }
    claims
}

pub fn id_token(
    grant: &Grant,
    access_token: Option<&str>,
    code: Option<&str>,
    with_nonce: bool,
) -> String {
    let mut claims = id_claims(grant, with_nonce);
    if let Some(access_token) = access_token {
        claims.insert("at_hash", jwt::half_hash(access_token));
    }
    if let Some(code) = code {
        claims.insert("c_hash", jwt::half_hash(code));
    }
    jwt::sign(&claims)
}

fn wants_id_token(grant: &Grant) -> bool {
    grant
        .scope
        .split_whitespace()
        .any(|scope| scope == "openid")
}

/// The body of a token response for a grant with a user.
pub fn token_response(grant: &Grant, refresh_token: Option<String>, with_nonce: bool) -> Object {
    let access_token = access_token(grant);
    let refresh_token = refresh_token.unwrap_or_else(|| {
        let token = random::token();
        REFRESH_TOKENS.insert(token.clone(), grant.clone(), store::REFRESH_TTL);
        token
    });
    let mut body = crate::object! {
        "access_token" => &access_token,
        "token_type" => "Bearer",
        "expires_in" => TOKEN_TTL,
        "refresh_token" => refresh_token,
        "scope" => &grant.scope,
    };
    if wants_id_token(grant) {
        body.insert(
            "id_token",
            id_token(grant, Some(&access_token), None, with_nonce),
        );
    }
    body
}

/// `client_credentials`: a token for the client itself, with no user.
pub fn client_token_response(client_id: &str, scope: &str, audience: Option<String>) -> Object {
    let now = time::now();
    let claims = crate::object! {
        "iss" => context::get().issuer(),
        "sub" => client_id,
        "aud" => audience.unwrap_or_else(|| client_id.to_string()),
        "exp" => now + TOKEN_TTL,
        "iat" => now,
        "nbf" => now,
        "jti" => random::hex_id(),
        "client_id" => client_id,
        "scope" => scope,
    };
    crate::object! {
        "access_token" => jwt::sign(&claims),
        "token_type" => "Bearer",
        "expires_in" => TOKEN_TTL,
        "scope" => scope,
    }
}

/// The claims of an access token that describe its user.
pub fn user_claims(claims: &Object) -> Object {
    const TOKEN_CLAIMS: &[&str] = &[
        "iss",
        "aud",
        "exp",
        "iat",
        "nbf",
        "jti",
        "client_id",
        "scope",
        "sid",
    ];
    let mut out = Object::new();
    for (key, value) in claims.iter() {
        if !TOKEN_CLAIMS.contains(&key.as_str()) {
            out.insert(key.clone(), value.clone());
        }
    }
    out
}

/// An OAuth error code is printable ASCII without `"` and `\` (RFC 6749).
pub fn is_valid_error_code(code: &str) -> bool {
    !code.is_empty()
        && code
            .chars()
            .all(|c| matches!(c, '\x20'..='\x7e') && c != '"' && c != '\\')
}

pub fn error(status: u16, error: &str, description: &str) -> crate::http::Response {
    crate::http::Response::json(
        status,
        crate::object! { "error" => error, "error_description" => description },
    )
    .header("Cache-Control", "no-store")
}

pub fn scopes_json() -> Value {
    Value::from(SCOPES.to_vec())
}
