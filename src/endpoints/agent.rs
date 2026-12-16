//! `GET`, `PUT` and `DELETE /api/agent`: the answer of agent mode, as the
//! agent commands (`mock-sso user|error|cancel|response|status|reset`) read
//! and set it. `PUT` takes `{ user } | { error: { code, message } } |
//! { cancel: true }`, with `patch` and `replace` to edit the response;
//! `DELETE` goes back to the default user.

use super::json_error;
use crate::agent::{self, Answer};
use crate::context;
use crate::http::{Request, Response};

fn status() -> Response {
    match agent::status() {
        Some(status) => Response::json(200, status).header("Cache-Control", "no-store"),
        None => json_error(
            404,
            "mock-sso is not in agent mode: start it with mock-sso --agent",
        ),
    }
}

pub fn get(_request: &Request) -> Response {
    status()
}

pub fn put(request: &Request) -> Response {
    if !agent::enabled() {
        return status();
    }
    let answer = request.json().and_then(|body| {
        Answer::from_json(&body, &context::get().users.users().unwrap_or_default())
    });
    match answer {
        Ok(answer) => {
            agent::set(answer);
            status()
        }
        Err(message) => json_error(400, message),
    }
}

pub fn delete(_request: &Request) -> Response {
    agent::reset();
    status()
}
