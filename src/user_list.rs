//! The users of the login page, kept in one file: the `--users` file, else
//! `~/.mock-sso/users/<port>.json`, which starts with Jane Doe and John Doe.
//! Every browser, private window and tunnel address sees the same list, and
//! it outlives a restart. With `--lock` the list is read only.
//!
//! The file is a JSON array of `{ email, name?, sub?, attributes? }`, the
//! users as they are written, so a `--users` file in a project stays as its
//! author wrote it until the list is changed on the page.

use crate::json::{self, Object, Value};
use crate::users::User;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub enum WriteError {
    /// The list sent is not one: the sender's fault.
    Invalid(String),
    /// mock-sso was started with `--lock`.
    Locked,
    /// The file could not be written.
    Io(String),
}

pub struct UserList {
    path: PathBuf,
    locked: bool,
    /// The email of the user of the last sign-in, kept in memory so a sign-in
    /// does not write the file.
    last_used: Mutex<Option<String>>,
    file: Mutex<()>,
}

impl UserList {
    pub fn new(path: PathBuf, locked: bool) -> UserList {
        UserList {
            path,
            locked,
            last_used: Mutex::new(None),
            file: Mutex::new(()),
        }
    }

    /// The file of the port, written with the default users when it is
    /// missing.
    pub fn for_port(port: u16, locked: bool) -> Result<UserList, String> {
        let dir = crate::settings::data_dir().ok_or("There is no home folder for ~/.mock-sso")?;
        let list = UserList::new(dir.join("users").join(format!("{port}.json")), locked);
        if !list.path.exists() {
            list.save(&default_users())
                .map_err(|err| format!("{}: {err}", list.path.display()))?;
        }
        Ok(list)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn locked(&self) -> bool {
        self.locked
    }

    /// The users as they are written in the file.
    pub fn read(&self) -> Result<Vec<Value>, String> {
        let _guard = self.file.lock().unwrap_or_else(|err| err.into_inner());
        let failed = |err: String| format!("{}: {err}", self.path.display());
        let text = std::fs::read_to_string(&self.path).map_err(|err| failed(err.to_string()))?;
        let value = json::parse(&text).map_err(failed)?;
        validate(&value).map_err(failed)
    }

    pub fn users(&self) -> Result<Vec<User>, String> {
        Ok(self
            .read()?
            .iter()
            .filter_map(|user| User::from_json(user).ok())
            .collect())
    }

    /// Replaces the list. The file is written next to its place and renamed,
    /// so a reader never sees half of it.
    pub fn write(&self, list: &Value) -> Result<(), WriteError> {
        if self.locked {
            return Err(WriteError::Locked);
        }
        let users = validate(list).map_err(WriteError::Invalid)?;
        let _guard = self.file.lock().unwrap_or_else(|err| err.into_inner());
        self.save(&users)
            .map_err(|err| WriteError::Io(format!("{}: {err}", self.path.display())))
    }

    fn save(&self, users: &[Value]) -> std::io::Result<()> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let partial = self.path.with_extension("json.partial");
        let text = json::pretty(&Value::Array(users.to_vec())) + "\n";
        std::fs::write(&partial, text)?;
        std::fs::rename(&partial, &self.path)
    }

    pub fn last_used(&self) -> Option<String> {
        self.last_used
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .clone()
    }

    pub fn set_last_used(&self, email: &str) {
        *self.last_used.lock().unwrap_or_else(|err| err.into_inner()) = Some(email.to_string());
    }

    /// `{ file, locked, users, lastUsed }`, for the page.
    pub fn to_json(&self) -> Result<Object, String> {
        Ok(crate::object! {
            "file" => self.path.display().to_string(),
            "locked" => self.locked,
            "users" => Value::Array(self.read()?),
            "lastUsed" => self.last_used().map_or(Value::Null, Value::String),
        })
    }
}

fn default_users() -> Vec<Value> {
    [
        ("jane.doe@acme.com", "Jane Doe"),
        ("john.doe@acme.com", "John Doe"),
    ]
    .into_iter()
    .map(|(email, name)| Value::Object(crate::object! { "email" => email, "name" => name }))
    .collect()
}

/// A JSON array of users, each one a user mock-sso can sign in as.
fn validate(list: &Value) -> Result<Vec<Value>, String> {
    let Value::Array(users) = list else {
        return Err("expected a JSON array of users".to_string());
    };
    for (index, user) in users.iter().enumerate() {
        User::from_json(user).map_err(|err| format!("user {}: {err}", index + 1))?;
    }
    Ok(users.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("mock-sso-user-list-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("users.json")
    }

    #[test]
    fn keeps_what_is_written_as_it_is_written() {
        let list = UserList::new(temp_file("roundtrip"), false);
        assert!(list.read().is_err(), "a missing file");
        let written = json::parse(
            r#"[{"email":"ada@example.com","attributes":{"groups":["admins"]}},{"email":"al@x.io"}]"#,
        )
        .unwrap();
        assert!(list.write(&written).is_ok());
        assert_eq!(Value::Array(list.read().unwrap()), written);
        assert_eq!(list.users().unwrap()[0].name, "Ada");
        let text = std::fs::read_to_string(list.path()).unwrap();
        assert!(text.starts_with("[\n  {\n    \"email\""), "{text}");
    }

    #[test]
    fn rejects_a_list_that_is_not_one() {
        let list = UserList::new(temp_file("invalid"), false);
        let invalid = |text: &str| list.write(&json::parse(text).unwrap()).is_err();
        assert!(invalid(r#"{"users":[]}"#));
        assert!(invalid(r#"[{"name":"Ada"}]"#));
        assert!(invalid(r#"[{"email":"a@x.io","attributes":[]}]"#));
        assert!(!list.path().exists());
    }

    #[test]
    fn a_locked_list_is_not_written() {
        let list = UserList::new(temp_file("locked"), true);
        let written = json::parse(r#"[{"email":"ada@example.com"}]"#).unwrap();
        assert!(matches!(list.write(&written), Err(WriteError::Locked)));
        assert!(!list.path().exists());
    }

    #[test]
    fn remembers_the_last_used_user() {
        let list = UserList::new(temp_file("last-used"), true);
        assert_eq!(list.last_used(), None);
        list.set_last_used("ada@example.com");
        assert_eq!(list.last_used().as_deref(), Some("ada@example.com"));
    }
}
