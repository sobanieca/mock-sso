//! The users of the login page, kept by the server in
//! `~/.mock-sso/users/<port>.json` when mock-sso starts without a `--users`
//! file. Every browser, private window and tunnel address of the port sees
//! the same list, and it outlives a restart.
//!
//! The file holds what the login page keeps: `{ users, seededEmails }`. The
//! users are the objects of the page, stored as they are sent.

use crate::json::{self, Object, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub enum WriteError {
    /// The list sent is not one: the sender's fault.
    Invalid(String),
    /// The file could not be written.
    Io(String),
}

pub struct SavedUsers {
    path: PathBuf,
    lock: Mutex<()>,
}

impl SavedUsers {
    pub fn for_port(port: u16) -> Option<SavedUsers> {
        crate::settings::data_dir()
            .map(|dir| SavedUsers::at(dir.join("users").join(format!("{port}.json"))))
    }

    pub fn at(path: PathBuf) -> SavedUsers {
        SavedUsers {
            path,
            lock: Mutex::new(()),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The saved list, or an empty one when the file is missing or broken.
    pub fn read(&self) -> Object {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        std::fs::read_to_string(&self.path)
            .ok()
            .and_then(|text| json::parse(&text).ok())
            .and_then(|value| match value {
                Value::Object(object) => validate(&object).ok(),
                _ => None,
            })
            .unwrap_or_else(empty)
    }

    /// Replaces the saved list. The file is written next to its place and
    /// renamed, so a reader never sees half of it.
    pub fn write(&self, list: &Object) -> Result<(), WriteError> {
        let list = validate(list).map_err(WriteError::Invalid)?;
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let failed =
            |err: std::io::Error| WriteError::Io(format!("{}: {err}", self.path.display()));
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(failed)?;
        }
        let partial = self.path.with_extension("json.partial");
        std::fs::write(&partial, json::stringify(&Value::Object(list.clone()))).map_err(failed)?;
        std::fs::rename(&partial, &self.path).map_err(failed)
    }
}

fn empty() -> Object {
    crate::object! {
        "users" => Value::Array(Vec::new()),
        "seededEmails" => Value::Array(Vec::new()),
    }
}

fn validate(list: &Object) -> Result<Object, String> {
    let Some(Value::Array(users)) = list.get("users") else {
        return Err("users must be an array".to_string());
    };
    for (index, user) in users.iter().enumerate() {
        let Value::Object(user) = user else {
            return Err(format!("user {} must be a JSON object", index + 1));
        };
        if user.get_str("email").is_none() {
            return Err(format!("user {} needs an email", index + 1));
        }
    }
    let seeded = match list.get("seededEmails") {
        None => Vec::new(),
        Some(Value::Array(emails)) if emails.iter().all(|email| email.as_str().is_some()) => {
            emails.clone()
        }
        Some(_) => return Err("seededEmails must be an array of emails".to_string()),
    };
    Ok(crate::object! {
        "users" => Value::Array(users.clone()),
        "seededEmails" => Value::Array(seeded),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "mock-sso-saved-users-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("users").join("9090.json")
    }

    fn list(text: &str) -> Object {
        match json::parse(text).unwrap() {
            Value::Object(object) => object,
            _ => panic!("not an object"),
        }
    }

    #[test]
    fn starts_empty_and_keeps_what_is_written() {
        let saved = SavedUsers::at(temp_file("roundtrip"));
        assert_eq!(saved.read(), empty());
        let written = list(
            r#"{"users":[{"id":"a1","email":"ada@example.com","lastUsedAt":5}],"seededEmails":["ada@example.com"]}"#,
        );
        assert!(saved.write(&written).is_ok());
        assert_eq!(saved.read(), written);
        let again = SavedUsers::at(saved.path().to_path_buf());
        assert_eq!(again.read(), written);
    }

    #[test]
    fn rejects_a_list_that_is_not_one() {
        let saved = SavedUsers::at(temp_file("invalid"));
        assert!(saved.write(&list(r#"{"users":{}}"#)).is_err());
        assert!(saved.write(&list(r#"{"users":[{"name":"Ada"}]}"#)).is_err());
        assert!(
            saved
                .write(&list(r#"{"users":[],"seededEmails":[1]}"#))
                .is_err()
        );
        assert!(!saved.path().exists());
    }

    #[test]
    fn a_broken_file_reads_as_empty() {
        let saved = SavedUsers::at(temp_file("broken"));
        std::fs::create_dir_all(saved.path().parent().unwrap()).unwrap();
        std::fs::write(saved.path(), "{not json").unwrap();
        assert_eq!(saved.read(), empty());
    }
}
