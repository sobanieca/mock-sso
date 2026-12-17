//! The agent commands: `mock-sso user|error|cancel|response|status|reset`
//! set and show the answer of a mock-sso started with `--agent`, through
//! `/api/agent` on `localhost:<port>`. The port is `-p`, else the one of the
//! last start. The secret of `--auth`, when one was made, goes with them.

use crate::args::DEFAULT_PORT;
use crate::json::{self, Object, Value};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

pub const COMMANDS: [&str; 6] = ["user", "error", "cancel", "response", "status", "reset"];

const USAGE: &str = "Usage:
  mock-sso user <email> [--name <name>] [--sub <sub>] [--attr <name>=<value>]...
  mock-sso user '<user json>'
  mock-sso error <code> [<message>]
  mock-sso cancel
  mock-sso response [<merge patch json> | @<file> | -] [--replace <from> <to>]...
  mock-sso status
  mock-sso reset
Each takes -p <port> (default: the port of the last start)";

fn usage(problem: &str) -> String {
    format!("{problem}\n\n{USAGE}")
}

/// The port of `-p`, and the other arguments.
fn split_port(args: &[String]) -> Result<(Option<u16>, Vec<String>), String> {
    let mut port = None;
    let mut rest = Vec::new();
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        let value = if let Some(value) = arg.strip_prefix("--port=") {
            Some(value.to_string())
        } else if arg == "-p" || arg == "--port" {
            index += 1;
            Some(
                args.get(index)
                    .cloned()
                    .ok_or(format!("{arg} needs a value"))?,
            )
        } else {
            None
        };
        match value {
            Some(value) => {
                port = Some(
                    value
                        .parse::<u16>()
                        .ok()
                        .filter(|port| *port > 0)
                        .ok_or_else(|| format!("Invalid port '{value}'"))?,
                );
            }
            None => rest.push(arg.clone()),
        }
        index += 1;
    }
    Ok((port, rest))
}

fn last_port() -> u16 {
    crate::last_command::read()
        .and_then(|args| crate::args::parse(&args).ok())
        .map_or(DEFAULT_PORT, |options| options.port)
}

/// A value of `--attr`: JSON when it reads as JSON other than a string (a
/// number, `true`, `false`, `null`, an array or an object), else the text.
fn attribute_value(text: &str) -> Value {
    match json::parse(text) {
        Ok(Value::String(_)) | Err(_) => Value::String(text.to_string()),
        Ok(value) => value,
    }
}

fn user_answer(args: &[String]) -> Result<Object, String> {
    let Some((first, options)) = args.split_first() else {
        return Err(usage("mock-sso user needs an email"));
    };
    if first.trim_start().starts_with('{') {
        if !options.is_empty() {
            return Err(usage("A user given as JSON takes no other options"));
        }
        let user = json::parse(first).map_err(|err| format!("The user is not JSON: {err}"))?;
        return Ok(crate::object! { "user" => user });
    }
    let mut user = crate::object! { "email" => first.as_str() };
    let mut attributes = Object::new();
    let mut index = 0;
    while index < options.len() {
        let option = options[index].as_str();
        let value = options
            .get(index + 1)
            .ok_or_else(|| usage(&format!("{option} needs a value")))?;
        match option {
            "--name" | "--sub" => user.insert(&option[2..], value.as_str()),
            "--attr" => {
                let (name, text) = value
                    .split_once('=')
                    .filter(|(name, _)| !name.is_empty())
                    .ok_or_else(|| usage("--attr takes <name>=<value>"))?;
                let value = attribute_value(text);
                let value = match attributes.remove(name) {
                    Some(Value::Array(mut items)) if !matches!(value, Value::Array(_)) => {
                        items.push(value);
                        Value::Array(items)
                    }
                    Some(earlier) => Value::Array(vec![earlier, value]),
                    None => value,
                };
                attributes.insert(name, value);
            }
            other => return Err(usage(&format!("Unknown option '{other}' of mock-sso user"))),
        }
        index += 2;
    }
    if !attributes.is_empty() {
        user.insert("attributes", attributes);
    }
    Ok(crate::object! { "user" => user })
}

fn error_answer(args: &[String]) -> Result<Object, String> {
    match args {
        [code] => Ok(crate::object! { "error" => crate::object! { "code" => code } }),
        [code, message] => Ok(crate::object! {
            "error" => crate::object! { "code" => code, "message" => message },
        }),
        [] => Err(usage("mock-sso error needs a code, such as access_denied")),
        _ => Err(usage(
            "mock-sso error takes a code and a message: quote the message",
        )),
    }
}

fn read_patch(source: &str) -> Result<Value, String> {
    let text = if source == "-" {
        let mut text = String::new();
        std::io::stdin()
            .read_to_string(&mut text)
            .map_err(|err| format!("Failed to read the patch from stdin: {err}"))?;
        text
    } else if let Some(path) = source.strip_prefix('@') {
        std::fs::read_to_string(path).map_err(|err| format!("{path}: {err}"))?
    } else {
        source.to_string()
    };
    match json::parse(&text) {
        Ok(Value::Object(patch)) => Ok(Value::Object(patch)),
        Ok(_) => Err("The patch is a JSON object".to_string()),
        Err(err) => Err(format!("The patch is not JSON: {err}")),
    }
}

/// The answer that is set, with the edits of `args` in place of its own.
fn response_answer(args: &[String], current: &Object) -> Result<Object, String> {
    let mut patch = None;
    let mut replace = Vec::new();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--replace" => {
                let (Some(from), Some(to)) = (args.get(index + 1), args.get(index + 2)) else {
                    return Err(usage("--replace takes <from> <to>"));
                };
                replace.push(Value::from(vec![from.as_str(), to.as_str()]));
                index += 3;
            }
            source if patch.is_none() => {
                patch = Some(read_patch(source)?);
                index += 1;
            }
            _ => return Err(usage("mock-sso response takes one patch")),
        }
    }
    let mut answer = current.clone();
    answer.remove("patch");
    answer.remove("replace");
    if let Some(patch) = patch {
        answer.insert("patch", patch);
    }
    if !replace.is_empty() {
        answer.insert("replace", Value::Array(replace));
    }
    Ok(answer)
}

struct Reply {
    status: u16,
    body: Object,
}

fn request(port: u16, method: &str, body: Option<&Object>) -> Result<Reply, String> {
    let not_running = |err: std::io::Error| {
        format!(
            "No mock-sso answers on port {port} ({err}). Start it with: mock-sso --agent -p {port}"
        )
    };
    let mut stream = TcpStream::connect(("127.0.0.1", port)).map_err(not_running)?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let body = body
        .map(|body| json::stringify(&Value::Object(body.clone())))
        .unwrap_or_default();
    let cookie = crate::auth::read()
        .map(|secret| format!("Cookie: {}={secret}\r\n", crate::auth::COOKIE))
        .unwrap_or_default();
    let head = format!(
        "{method} /api/agent HTTP/1.1\r\nHost: localhost:{port}\r\nConnection: close\r\n{cookie}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    stream
        .write_all(format!("{head}{body}").as_bytes())
        .map_err(not_running)?;
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).map_err(not_running)?;
    let raw = String::from_utf8_lossy(&raw);
    let (head, body) = raw.split_once("\r\n\r\n").unwrap_or((&raw, ""));
    let status = head
        .split(' ')
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap_or(0);
    let not_mock_sso = || {
        format!(
            "What answers on port {port} is not mock-sso {}",
            crate::VERSION
        )
    };
    match json::parse(body) {
        Ok(Value::Object(body)) => Ok(Reply { status, body }),
        _ => Err(not_mock_sso()),
    }
}

/// The status, or the message of the error the server answered.
fn checked(reply: Reply) -> Result<Object, String> {
    match reply.status {
        200 => Ok(reply.body),
        _ => Err(reply
            .body
            .get_str("message")
            .unwrap_or("mock-sso refused the request")
            .to_string()),
    }
}

fn print_summary(status: &Object) {
    println!("{}", status.get_str("summary").unwrap_or_default());
}

pub fn execute(command: &str, args: &[String]) -> Result<(), String> {
    let (port, args) = split_port(args)?;
    let port = port.unwrap_or_else(last_port);
    let set = |answer: Object| -> Result<(), String> {
        print_summary(&checked(request(port, "PUT", Some(&answer))?)?);
        Ok(())
    };
    match (command, args.as_slice()) {
        ("user", args) => set(user_answer(args)?),
        ("error", args) => set(error_answer(args)?),
        ("cancel", []) => set(crate::object! { "cancel" => true }),
        ("response", args) => {
            let status = checked(request(port, "GET", None)?)?;
            let Some(Value::Object(current)) = status.get("answer") else {
                return Err("mock-sso answered no answer".to_string());
            };
            set(response_answer(args, current)?)
        }
        ("status", []) => {
            let status = checked(request(port, "GET", None)?)?;
            println!("{}", json::pretty(&Value::Object(status)));
            Ok(())
        }
        ("reset", []) => {
            print_summary(&checked(request(port, "DELETE", None)?)?);
            Ok(())
        }
        (command, _) => Err(usage(&format!("mock-sso {command} takes no arguments"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    fn text(object: &Object) -> String {
        json::stringify(&Value::Object(object.clone()))
    }

    #[test]
    fn takes_the_port_anywhere() {
        let (port, rest) = split_port(&args(&["ada@x.io", "-p", "9191", "--name", "Ada"])).unwrap();
        assert_eq!(port, Some(9191));
        assert_eq!(rest, args(&["ada@x.io", "--name", "Ada"]));
        assert!(split_port(&args(&["--port=x"])).is_err());
    }

    #[test]
    fn builds_a_user() {
        let answer = user_answer(&args(&[
            "ada@x.io",
            "--name",
            "Ada Lovelace",
            "--attr",
            "groups=admins",
            "--attr",
            "groups=devs",
            "--attr",
            "level=3",
            "--attr",
            "zip=02134",
            "--attr",
            "roles=[\"a\"]",
            "--attr",
            "roles=b",
        ]))
        .unwrap();
        assert_eq!(
            text(&answer),
            r#"{"user":{"email":"ada@x.io","name":"Ada Lovelace","attributes":{"groups":["admins","devs"],"level":3,"zip":"02134","roles":["a","b"]}}}"#
        );
        let json = user_answer(&args(&[r#"{"email":"a@b.c"}"#])).unwrap();
        assert_eq!(text(&json), r#"{"user":{"email":"a@b.c"}}"#);
        assert!(user_answer(&args(&[])).is_err());
        assert!(user_answer(&args(&["a@b.c", "--attr", "x"])).is_err());
        assert!(user_answer(&args(&["a@b.c", "--nope", "x"])).is_err());
    }

    #[test]
    fn replaces_the_edits_of_the_answer() {
        let current = match json::parse(
            r#"{"user":{"email":"a@b.c"},"patch":{"a":1},"replace":[["x","y"]]}"#,
        )
        .unwrap()
        {
            Value::Object(object) => object,
            _ => panic!("an object"),
        };
        let edited = response_answer(
            &args(&[
                r#"{"params":{"id_token":{"exp":0}}}"#,
                "--replace",
                "<a>",
                "<b>",
            ]),
            &current,
        )
        .unwrap();
        assert_eq!(
            text(&edited),
            r#"{"user":{"email":"a@b.c"},"patch":{"params":{"id_token":{"exp":0}}},"replace":[["<a>","<b>"]]}"#
        );
        assert_eq!(
            text(&response_answer(&[], &current).unwrap()),
            r#"{"user":{"email":"a@b.c"}}"#
        );
        assert!(response_answer(&args(&["[1]"]), &current).is_err());
        assert!(response_answer(&args(&["--replace", "a"]), &current).is_err());
    }
}
