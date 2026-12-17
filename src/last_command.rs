//! The options of the last start, kept in `~/.mock-sso/last-command.json`:
//! a plain `mock-sso` starts with them again. Options replace them all, and
//! `--tunnel ""` alone starts with none. The options are written in full: the
//! tunnel with its scheme and the `--users` file with an absolute path, so
//! they work from any folder. `--agent` is not kept: agent mode runs only
//! when it is given.

use crate::args::{DEFAULT_PORT, Options};
use crate::json::{self, Value};
use std::path::PathBuf;

fn path() -> Option<PathBuf> {
    crate::settings::data_dir().map(|dir| dir.join("last-command.json"))
}

pub fn to_args(options: &Options) -> Vec<String> {
    let mut args = Vec::new();
    if options.port != DEFAULT_PORT {
        args.extend(["--port".to_string(), options.port.to_string()]);
    }
    if let Some(tunnel) = &options.tunnel {
        args.extend(["--tunnel".to_string(), tunnel.clone()]);
    }
    if let Some(file) = &options.users_file {
        let file = std::path::absolute(file)
            .map(|path| path.display().to_string())
            .unwrap_or_else(|_| file.clone());
        args.extend(["--users".to_string(), file]);
    }
    if options.lock {
        args.push("--lock".to_string());
    }
    if options.auth {
        args.push("--auth".to_string());
    }
    args
}

/// The arguments as a person would type them.
pub fn display(args: &[String]) -> String {
    let quoted = args.iter().map(|arg| {
        let plain = !arg.is_empty()
            && arg
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_./:@=+,%~".contains(c));
        match plain {
            true => arg.clone(),
            false => format!("'{}'", arg.replace('\'', r"'\''")),
        }
    });
    std::iter::once("mock-sso".to_string())
        .chain(quoted)
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn read() -> Option<Vec<String>> {
    let text = std::fs::read_to_string(path()?).ok()?;
    let Value::Array(items) = json::parse(&text).ok()? else {
        return None;
    };
    let args = items
        .iter()
        .map(|item| item.as_str().map(str::to_string))
        .collect::<Option<Vec<_>>>()?;
    (!args.is_empty()).then_some(args)
}

pub fn save(options: &Options) {
    let args = to_args(options);
    let Some(path) = path() else {
        return;
    };
    let Some(dir) = path.parent() else {
        return;
    };
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let partial = path.with_extension(format!("json.{}.partial", std::process::id()));
    let value = Value::Array(args.into_iter().map(Value::String).collect());
    if std::fs::write(&partial, json::stringify(&value)).is_ok() {
        let _ = std::fs::rename(&partial, &path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::args::parse;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn writes_the_options_in_full() {
        let options = parse(&args(&[
            "-t",
            "1.2.3.4:30185",
            "-p",
            "3000",
            "--lock",
            "--auth",
        ]))
        .unwrap();
        let written = to_args(&options);
        assert_eq!(
            written,
            args(&[
                "--port",
                "3000",
                "--tunnel",
                "http://1.2.3.4:30185",
                "--lock",
                "--auth"
            ])
        );
        assert_eq!(parse(&written).unwrap(), options);
        assert!(to_args(&parse(&[]).unwrap()).is_empty());
        assert!(to_args(&parse(&args(&["--agent"])).unwrap()).is_empty());
    }

    #[test]
    fn makes_the_users_file_absolute() {
        let written = to_args(&parse(&args(&["--users", "u.json"])).unwrap());
        assert_eq!(written[0], "--users");
        assert!(PathBuf::from(&written[1]).is_absolute());
        assert!(written[1].ends_with("u.json"));
    }

    #[test]
    fn quotes_what_the_shell_would_split() {
        assert_eq!(
            display(&args(&[
                "--tunnel",
                "https://a.io",
                "--users",
                "/my files/u.json"
            ])),
            "mock-sso --tunnel https://a.io --users '/my files/u.json'"
        );
    }
}
