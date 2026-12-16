//! `POST /api/logins/<id>`: the login page picked a user (`{ user }`),
//! cancelled (`{ cancel: true }`) or chose an error to return
//! (`{ error: { code, message } }`). Answers how the browser goes back to the
//! app: `{ redirect }` or `{ post: { action, fields } }`.
//!
//! With `draft: true`, a user or an error answers `{ draft }` instead: the
//! response for the person to edit, and the sign-in waits. The edited draft
//! comes back as `{ response }` and is signed and sent.

use super::json_error;
use crate::delivery::Delivery;
use crate::http::{Request, Response};
use crate::json::{Object, Value};
use crate::saml::Outcome;
use crate::store::{DRAFT_GRANTS, LOGIN_TTL, LOGINS, LoginRequest};
use crate::users::User;

enum Answer {
    SignIn(User),
    Cancel,
    Error { code: String, message: String },
}

fn answer(body: &Object) -> Result<Answer, String> {
    if body.is_true("cancel") {
        return Ok(Answer::Cancel);
    }
    if let Some(Value::Object(error)) = body.get("error") {
        let code = error.get_str("code").unwrap_or_default().trim().to_string();
        if !crate::oidc::is_valid_error_code(&code) {
            return Err(
                "An error needs a code of printable characters, such as access_denied".to_string(),
            );
        }
        let message = error
            .get_str("message")
            .unwrap_or_default()
            .trim()
            .to_string();
        return Ok(Answer::Error { code, message });
    }
    match body.get("user") {
        Some(value) => User::from_json(value).map(Answer::SignIn),
        None => Err(
            "Send { user }, { cancel: true }, { error: { code, message } } or { response }"
                .to_string(),
        ),
    }
}

const EXPIRED: &str = "This sign-in has expired or was already used. Start it again from your app.";

fn delivered(delivery: Delivery) -> Response {
    Response::json(200, delivery.to_json()).header("Cache-Control", "no-store")
}

/// The response for the person to edit; the sign-in stays where it is.
fn draft(id: &str, answer: Answer) -> Response {
    let Some(login) = LOGINS.get(id) else {
        return json_error(404, EXPIRED);
    };
    let draft = match (login, answer) {
        (LoginRequest::Oidc(oidc), Answer::SignIn(user)) => {
            let (grant, draft) = oidc.draft(user);
            DRAFT_GRANTS.insert(id.to_string(), grant, LOGIN_TTL);
            draft
        }
        (LoginRequest::Oidc(oidc), Answer::Error { code, message }) => {
            oidc.error_draft(&code, &message)
        }
        (LoginRequest::Saml(saml), Answer::SignIn(user)) => saml.draft(&Outcome::SignedIn(&user)),
        (LoginRequest::Saml(saml), Answer::Error { code, message }) => {
            saml.draft(&Outcome::failed(&code, &message))
        }
        (LoginRequest::Finished(delivery), _) => {
            LOGINS.remove(id);
            return delivered(delivery);
        }
        _ => {
            return json_error(
                400,
                "Only a user or an error can be edited before it is sent",
            );
        }
    };
    Response::json(200, crate::object! { "draft" => draft }).header("Cache-Control", "no-store")
}

fn send_edited(id: &str, edit: &Object) -> Response {
    let Some(login) = LOGINS.get(id) else {
        return json_error(404, EXPIRED);
    };
    let delivery = match login {
        LoginRequest::Oidc(_) => crate::oidc::send_edited(edit, DRAFT_GRANTS.get(id)),
        LoginRequest::Saml(_) => crate::saml::send_edited(edit),
        LoginRequest::Finished(delivery) => Ok(delivery),
    };
    match delivery {
        Ok(delivery) => {
            LOGINS.remove(id);
            DRAFT_GRANTS.remove(id);
            delivered(delivery)
        }
        Err(message) => json_error(400, message),
    }
}

pub fn handle(request: &Request, id: &str) -> Response {
    let body = match request.json() {
        Ok(body) => body,
        Err(message) => return json_error(400, message),
    };
    if let Some(Value::Object(edit)) = body.get("response") {
        return send_edited(id, edit);
    }
    let answer = match answer(&body) {
        Ok(answer) => answer,
        Err(message) => return json_error(400, message),
    };
    if body.is_true("draft") && !matches!(answer, Answer::Cancel) {
        return draft(id, answer);
    }
    let Some(login) = LOGINS.take(id) else {
        return json_error(404, EXPIRED);
    };
    DRAFT_GRANTS.remove(id);
    if let Answer::SignIn(user) = &answer {
        crate::context::get().users.set_last_used(&user.email);
    }
    let delivery = match (login, answer) {
        (LoginRequest::Oidc(oidc), Answer::SignIn(user)) => oidc.complete(user),
        (LoginRequest::Oidc(oidc), Answer::Cancel) => oidc.cancel(),
        (LoginRequest::Oidc(oidc), Answer::Error { code, message }) => {
            oidc.simulate_error(&code, &message)
        }
        (LoginRequest::Saml(saml), Answer::SignIn(user)) => saml.complete(&user),
        (LoginRequest::Saml(saml), Answer::Cancel) => saml.cancel(),
        (LoginRequest::Saml(saml), Answer::Error { code, message }) => {
            saml.simulate_error(&code, &message)
        }
        (LoginRequest::Finished(delivery), _) => delivery,
    };
    delivered(delivery)
}
