//! `GET /api/users` and `PUT /api/users`: the users of the login page, kept
//! in one file (see `src/user_list.rs`). `PUT` sends the whole list,
//! `{ users }`, and is refused when mock-sso was started with `--lock`.

use super::json_error;
use crate::context;
use crate::http::{Request, Response};
use crate::json::Value;
use crate::user_list::WriteError;

pub fn get(_request: &Request) -> Response {
    match context::get().users.to_json() {
        Ok(list) => Response::json(200, list).header("Cache-Control", "no-store"),
        Err(message) => json_error(500, message),
    }
}

pub fn put(request: &Request) -> Response {
    let list = match request.json() {
        Ok(body) => body.get("users").cloned().unwrap_or(Value::Null),
        Err(err) => return json_error(400, format!("Invalid JSON: {err}")),
    };
    match context::get().users.write(&list) {
        Ok(()) => Response::json(200, crate::object! { "ok" => true }),
        Err(WriteError::Invalid(message)) => json_error(400, message),
        Err(WriteError::Locked) => json_error(
            403,
            "The users are locked: mock-sso was started with --lock",
        ),
        Err(WriteError::Io(message)) => json_error(500, message),
    }
}
