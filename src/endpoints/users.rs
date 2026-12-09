//! `GET /api/users` and `PUT /api/users`: the users the server keeps for the
//! login page (see `src/saved_users.rs`). A start with `--users` keeps none:
//! the list then lives in the browser.

use super::json_error;
use crate::context;
use crate::http::{Request, Response};
use crate::json::Value;
use crate::saved_users::{SavedUsers, WriteError};

fn saved_users() -> Result<&'static SavedUsers, Response> {
    context::get()
        .saved_users
        .as_ref()
        .ok_or_else(|| match crate::agent::enabled() {
            true => json_error(404, "mock-sso runs in agent mode: it keeps no users"),
            false => json_error(
                404,
                "mock-sso was started with --users: the users live in the browser",
            ),
        })
}

pub fn get(_request: &Request) -> Response {
    match saved_users() {
        Ok(saved) => Response::json(200, saved.read()).header("Cache-Control", "no-store"),
        Err(response) => response,
    }
}

pub fn put(request: &Request) -> Response {
    let saved = match saved_users() {
        Ok(saved) => saved,
        Err(response) => return response,
    };
    let list = match request.json() {
        Ok(list) => list,
        Err(err) => return json_error(400, format!("Invalid JSON: {err}")),
    };
    match saved.write(&list) {
        Ok(()) => Response::json(200, crate::object! { "ok" => true }),
        Err(WriteError::Invalid(message)) => json_error(400, message),
        Err(WriteError::Io(message)) => json_error(500, message),
    }
}

pub fn info(saved: &SavedUsers) -> Value {
    let mut list = saved.read();
    list.insert("file", saved.path().display().to_string());
    Value::Object(list)
}
