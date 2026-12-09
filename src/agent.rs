//! Agent mode (`--agent`): there is no login page. Every sign-in is answered
//! right away with the answer that `mock-sso user|error|cancel|response` set
//! through `/api/agent`: a user, an error, a cancel, and edits of the
//! response. The answer lives in memory, so every start begins with the
//! default user. The last sign-ins are kept with what was sent back.

use crate::delivery::Delivery;
use crate::endpoints::login_request::describe;
use crate::http::{Body, Response};
use crate::json::{self, Object, Value};
use crate::store::LoginRequest;
use crate::users::User;
use crate::{base64, oidc, saml, time, xml};
use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, OnceLock};

const KEPT_SIGN_INS: usize = 20;
const CANCELLED: &str = "The sign-in was cancelled";

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    SignIn(User),
    Error { code: String, message: String },
    Cancel,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub outcome: Outcome,
    /// A JSON merge patch on the draft of the response, the one the login
    /// page edits.
    pub patch: Option<Object>,
    /// Text replaced in the SAML response XML before it is signed.
    pub replace: Vec<(String, String)>,
}

struct State {
    default_user: User,
    answer: Answer,
    sign_ins: VecDeque<Object>,
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();

fn signs_in(user: User) -> Answer {
    Answer {
        outcome: Outcome::SignIn(user),
        patch: None,
        replace: Vec::new(),
    }
}

/// Turns agent mode on, with `default_user` as the answer.
pub fn init(default_user: User) {
    let state = State {
        answer: signs_in(default_user.clone()),
        default_user,
        sign_ins: VecDeque::new(),
    };
    if STATE.set(Mutex::new(state)).is_err() {
        panic!("agent mode is turned on once");
    }
}

pub fn enabled() -> bool {
    STATE.get().is_some()
}

fn state() -> Option<MutexGuard<'static, State>> {
    STATE
        .get()
        .map(|state| state.lock().unwrap_or_else(|err| err.into_inner()))
}

/// A user given as JSON. A seeded user of the same email is the base: the
/// given fields replace its own, the given attributes are merged into its
/// attributes (a `null` attribute removes it).
fn user(value: &Value, seed_users: &[User]) -> Result<User, String> {
    let email = match value {
        Value::Object(given) => given.get_str("email").map(str::trim).unwrap_or_default(),
        _ => "",
    };
    match seed_users
        .iter()
        .find(|seeded| seeded.email.eq_ignore_ascii_case(email))
    {
        Some(seeded) => {
            let mut merged = seeded.to_json();
            json::merge_patch(&mut merged, value);
            if let Value::Object(user) = &mut merged {
                user.insert("email", &seeded.email);
            }
            User::from_json(&merged)
        }
        None => User::from_json(value),
    }
}

fn replacements(value: Option<&Value>) -> Result<Vec<(String, String)>, String> {
    let items = match value {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(items)) => items,
        Some(_) => return Err("replace is an array of [from, to] pairs".to_string()),
    };
    items
        .iter()
        .map(|item| match item {
            Value::Array(pair) => match pair.as_slice() {
                [Value::String(from), Value::String(to)] if !from.is_empty() => {
                    Ok((from.clone(), to.clone()))
                }
                _ => Err("A replacement is [from, to]: two strings, from not empty".to_string()),
            },
            _ => Err("replace is an array of [from, to] pairs".to_string()),
        })
        .collect()
}

impl Answer {
    /// Reads `{ user } | { error: { code, message } } | { cancel: true }`,
    /// with `patch` and `replace` to edit the response.
    pub fn from_json(body: &Object, seed_users: &[User]) -> Result<Answer, String> {
        let outcome = if body.is_true("cancel") {
            Outcome::Cancel
        } else if let Some(Value::Object(error)) = body.get("error") {
            let code = error.get_str("code").unwrap_or_default().trim().to_string();
            if !oidc::is_valid_error_code(&code) {
                return Err(
                    "An error needs a code of printable characters, such as access_denied"
                        .to_string(),
                );
            }
            let message = error.get_str("message").unwrap_or_default().trim();
            Outcome::Error {
                code,
                message: message.to_string(),
            }
        } else if let Some(value) = body.get("user") {
            Outcome::SignIn(user(value, seed_users)?)
        } else {
            return Err(
                "Send { user }, { error: { code, message } } or { cancel: true }".to_string(),
            );
        };
        let patch = match body.get("patch") {
            None | Some(Value::Null) => None,
            Some(Value::Object(patch)) => Some(patch.clone()),
            Some(_) => return Err("patch is a JSON object".to_string()),
        };
        let replace = replacements(body.get("replace"))?;
        let answer = Answer {
            outcome,
            patch,
            replace,
        };
        if answer.outcome == Outcome::Cancel && answer.is_edited() {
            return Err(
                "A cancel cannot be edited: send an error, such as access_denied, instead"
                    .to_string(),
            );
        }
        Ok(answer)
    }

    pub fn to_json(&self) -> Object {
        let mut answer = match &self.outcome {
            Outcome::SignIn(user) => crate::object! { "user" => user.to_json() },
            Outcome::Error { code, message } => crate::object! {
                "error" => crate::object! { "code" => code, "message" => message },
            },
            Outcome::Cancel => crate::object! { "cancel" => true },
        };
        if let Some(patch) = &self.patch {
            answer.insert("patch", patch.clone());
        }
        if !self.replace.is_empty() {
            let pairs: Vec<Value> = self
                .replace
                .iter()
                .map(|(from, to)| Value::from(vec![from.as_str(), to.as_str()]))
                .collect();
            answer.insert("replace", Value::Array(pairs));
        }
        answer
    }

    pub fn summary(&self) -> String {
        let outcome = match &self.outcome {
            Outcome::SignIn(user) => format!("signs in as {} <{}>", user.name, user.email),
            Outcome::Error { code, message } if message.is_empty() => {
                format!("answers the error {code}")
            }
            Outcome::Error { code, message } => format!("answers the error {code}: {message}"),
            Outcome::Cancel => "is cancelled (OIDC access_denied, SAML AuthnFailed)".to_string(),
        };
        let edited = match self.is_edited() {
            true => ", with the response edited",
            false => "",
        };
        format!("Every sign-in {outcome}{edited}")
    }

    fn is_edited(&self) -> bool {
        self.patch.is_some() || !self.replace.is_empty()
    }

    /// Applies the patch to the draft, then the replacements to its SAML XML
    /// in canonical form, the form the sent response has.
    fn edit(&self, draft: Object) -> Result<Object, String> {
        let mut value = Value::Object(draft);
        if let Some(patch) = &self.patch {
            json::merge_patch(&mut value, &Value::Object(patch.clone()));
        }
        let Value::Object(mut draft) = value else {
            return Err("The edited response is not a JSON object".to_string());
        };
        if let Some(text) = draft.get_str("xml") {
            let mut root = xml::parse(text)?;
            root.strip_indentation();
            let mut text = root.canonical(&[]);
            for (from, to) in &self.replace {
                if !text.contains(from.as_str()) {
                    return Err(format!(
                        "The text to replace is not in the SAML response: {from}"
                    ));
                }
                text = text.replace(from.as_str(), to);
            }
            draft.insert("xml", text);
        }
        Ok(draft)
    }
}

/// A user, or the error code and message of an error or a cancel.
fn user_or_error<'a>(
    outcome: &'a Outcome,
    cancel_code: &'static str,
) -> Result<&'a User, (&'a str, &'a str)> {
    match outcome {
        Outcome::SignIn(user) => Ok(user),
        Outcome::Error { code, message } => Err((code, message)),
        Outcome::Cancel => Err((cancel_code, CANCELLED)),
    }
}

fn delivery(login: LoginRequest, answer: &Answer) -> Result<Delivery, String> {
    let edited = answer.is_edited();
    match login {
        LoginRequest::Finished(delivery) => Ok(delivery),
        LoginRequest::Oidc(request) => {
            match (user_or_error(&answer.outcome, "access_denied"), edited) {
                (Ok(user), false) => Ok(request.complete(user.clone())),
                (Ok(user), true) => {
                    let (grant, draft) = request.draft(user.clone());
                    oidc::send_edited(&answer.edit(draft)?, Some(grant))
                }
                (Err((code, message)), false) => Ok(request.simulate_error(code, message)),
                (Err((code, message)), true) => {
                    oidc::send_edited(&answer.edit(request.error_draft(code, message))?, None)
                }
            }
        }
        LoginRequest::Saml(request) => {
            match (user_or_error(&answer.outcome, "AuthnFailed"), edited) {
                (Ok(user), false) => Ok(request.complete(user)),
                (Err((code, message)), false) => Ok(request.simulate_error(code, message)),
                (outcome, true) => {
                    let outcome = match outcome {
                        Ok(user) => saml::Outcome::SignedIn(user),
                        Err((code, message)) => saml::Outcome::failed(code, message),
                    };
                    saml::send_edited(&answer.edit(request.draft(&outcome))?)
                }
            }
        }
    }
}

/// The SAML response XML of a delivery, decoded.
fn saml_response(delivery: &Delivery) -> Option<String> {
    let Delivery::Post { fields, .. } = delivery else {
        return None;
    };
    let (_, encoded) = fields.iter().find(|(name, _)| name == "SAMLResponse")?;
    String::from_utf8(base64::decode(encoded).ok()?).ok()
}

/// Answers a sign-in with the answer that is set, and keeps a record of it.
pub fn answer(login: LoginRequest) -> Response {
    let Some(mut state) = state() else {
        return Response::text(500, "mock-sso is not in agent mode");
    };
    let answer = state.answer.clone();
    let mut record = crate::object! { "at" => time::iso(time::now()) };
    for (key, value) in describe(&login).iter().flat_map(Object::iter) {
        record.insert(key.clone(), value.clone());
    }
    record.insert("answer", answer.to_json());
    let result = delivery(login, &answer);
    match &result {
        Ok(delivery) => {
            record.insert("delivery", delivery.to_json());
            if let Some(response) = saml_response(delivery) {
                record.insert("samlResponse", response);
            }
        }
        Err(message) => record.insert("error", message.as_str()),
    }
    state.sign_ins.push_front(record);
    state.sign_ins.truncate(KEPT_SIGN_INS);
    drop(state);
    match result {
        Ok(delivery) => respond(delivery),
        Err(message) => Response::text(
            500,
            &format!("mock-sso could not send the response that is set: {message}"),
        ),
    }
}

/// Sends a delivery back to the app: a redirect, or a page that posts the
/// form right away.
pub fn respond(delivery: Delivery) -> Response {
    match delivery {
        Delivery::Redirect(url) => Response::redirect(&url),
        Delivery::Post { action, fields } => {
            let inputs: String = fields
                .iter()
                .map(|(name, value)| {
                    format!(
                        r#"<input type="hidden" name="{}" value="{}">"#,
                        xml::attribute(name),
                        xml::attribute(value)
                    )
                })
                .collect();
            let page = format!(
                r#"<!DOCTYPE html><html><head><meta charset="utf-8"><title>mock-sso</title></head><body><form method="post" action="{}">{inputs}<noscript><button type="submit">Continue</button></noscript></form><script>document.forms[0].submit()</script></body></html>"#,
                xml::attribute(&action)
            );
            Response::new(200, Body::Bytes(page.into_bytes()))
                .header("Content-Type", "text/html; charset=utf-8")
                .header("Cache-Control", "no-store")
        }
    }
}

/// The answer, its summary and the last sign-ins, newest first.
pub fn status() -> Option<Object> {
    let state = state()?;
    Some(crate::object! {
        "answer" => state.answer.to_json(),
        "summary" => state.answer.summary(),
        "signIns" => Value::Array(state.sign_ins.iter().cloned().map(Value::Object).collect()),
    })
}

pub fn set(answer: Answer) {
    if let Some(mut state) = state() {
        state.answer = answer;
    }
}

/// Back to the default user, and no sign-ins kept.
pub fn reset() {
    if let Some(mut state) = state() {
        state.answer = signs_in(state.default_user.clone());
        state.sign_ins.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(text: &str) -> Object {
        match json::parse(text).unwrap() {
            Value::Object(object) => object,
            _ => panic!("an object"),
        }
    }

    fn seeded() -> Vec<User> {
        let ada = json::parse(
            r#"{"email":"ada@x.io","name":"Ada Lovelace","attributes":{"groups":["admins"],"team":"R&D"}}"#,
        )
        .unwrap();
        vec![User::from_json(&ada).unwrap()]
    }

    #[test]
    fn reads_a_user_over_the_seeded_one() {
        let answer = Answer::from_json(
            &body(r#"{"user":{"email":"ADA@x.io","attributes":{"team":null,"level":3}}}"#),
            &seeded(),
        )
        .unwrap();
        let Outcome::SignIn(user) = &answer.outcome else {
            panic!("a user");
        };
        assert_eq!(user.name, "Ada Lovelace");
        assert_eq!(
            json::stringify(&Value::Object(user.attributes.clone())),
            r#"{"groups":["admins"],"level":3}"#
        );
        assert_eq!(
            answer.summary(),
            "Every sign-in signs in as Ada Lovelace <ada@x.io>"
        );
        let other = Answer::from_json(&body(r#"{"user":{"email":"al@x.io"}}"#), &seeded()).unwrap();
        assert_eq!(
            other.outcome,
            Outcome::SignIn(User::from_email("al@x.io").unwrap())
        );
    }

    #[test]
    fn reads_errors_cancels_and_edits() {
        let error = Answer::from_json(
            &body(r#"{"error":{"code":"consent_required"},"patch":{"params":{"x":"1"}},"replace":[["a","b"]]}"#),
            &[],
        )
        .unwrap();
        assert_eq!(
            json::stringify(&Value::Object(error.to_json())),
            r#"{"error":{"code":"consent_required","message":""},"patch":{"params":{"x":"1"}},"replace":[["a","b"]]}"#
        );
        assert_eq!(
            error.summary(),
            "Every sign-in answers the error consent_required, with the response edited"
        );
        let cancel = Answer::from_json(&body(r#"{"cancel":true}"#), &[]).unwrap();
        assert_eq!(
            cancel.summary(),
            "Every sign-in is cancelled (OIDC access_denied, SAML AuthnFailed)"
        );
        assert!(Answer::from_json(&body(r#"{"cancel":true,"patch":{}}"#), &[]).is_err());
        assert!(Answer::from_json(&body(r#"{"error":{"code":"a\"b"}}"#), &[]).is_err());
        assert!(
            Answer::from_json(
                &body(r#"{"user":{"email":"a@b.c"},"replace":[["","x"]]}"#),
                &[]
            )
            .is_err()
        );
        assert!(Answer::from_json(&body(r#"{}"#), &[]).is_err());
    }

    #[test]
    fn posts_a_form_with_escaped_values() {
        let response = respond(Delivery::Post {
            action: "https://sp/acs?a=1&b=2".to_string(),
            fields: vec![("RelayState".to_string(), r#"x"<y>"#.to_string())],
        });
        let Body::Bytes(page) = response.body else {
            panic!("a page");
        };
        let page = String::from_utf8(page).unwrap();
        assert!(
            page.contains(r#"action="https://sp/acs?a=1&amp;b=2""#),
            "{page}"
        );
        assert!(
            page.contains(r#"name="RelayState" value="x&quot;&lt;y>""#),
            "{page}"
        );
    }
}
