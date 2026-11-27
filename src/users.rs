//! A user that signs in, and the claims and attributes made from it.
//!
//! The users live in the browser (`localStorage`). The login page sends the
//! picked user with the sign-in, so the server keeps no user list. Users seeded
//! with `--users` or `--user`, and the default users, are handed to the page,
//! which adds them once.
//! An attribute of the same name as a standard claim replaces it.

use crate::json::{self, Object, Value};

#[derive(Clone, Debug, PartialEq)]
pub struct User {
    pub sub: String,
    pub email: String,
    pub name: String,
    /// Extra claims and attributes. A value is a string, or any JSON value.
    pub attributes: Object,
}

impl User {
    /// Reads `{ sub?, email, name?, attributes? }`. `sub` defaults to the email
    /// and `name` to the part of the email before `@`.
    pub fn from_json(value: &Value) -> Result<User, String> {
        let Value::Object(object) = value else {
            return Err("A user must be a JSON object".to_string());
        };
        let email = object
            .get_str("email")
            .map(str::trim)
            .filter(|email| !email.is_empty())
            .ok_or("A user needs an email")?
            .to_string();
        let sub = object
            .get_str("sub")
            .map(str::trim)
            .filter(|sub| !sub.is_empty())
            .map_or_else(|| email.clone(), str::to_string);
        let name = object
            .get_str("name")
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map_or_else(|| name_from_email(&email), str::to_string);
        let attributes = match object.get("attributes") {
            None | Some(Value::Null) => Object::new(),
            Some(Value::Object(attributes)) => attributes.clone(),
            Some(_) => return Err("The attributes of a user must be a JSON object".to_string()),
        };
        Ok(User {
            sub,
            email,
            name,
            attributes,
        })
    }

    pub fn from_email(email: &str) -> Result<User, String> {
        User::from_json(&Value::Object(crate::object! { "email" => email }))
    }

    pub fn to_json(&self) -> Value {
        Value::Object(crate::object! {
            "sub" => &self.sub,
            "email" => &self.email,
            "name" => &self.name,
            "attributes" => self.attributes.clone(),
        })
    }

    /// The OIDC claims: the standard ones, then the attributes.
    pub fn claims(&self) -> Object {
        let (given_name, family_name) = split_name(&self.name);
        let mut claims = crate::object! {
            "sub" => &self.sub,
            "email" => &self.email,
            "email_verified" => true,
            "name" => &self.name,
            "given_name" => given_name,
            "family_name" => family_name,
            "preferred_username" => &self.email,
        };
        for (key, value) in self.attributes.iter() {
            claims.insert(key.clone(), value.clone());
        }
        claims
    }

    /// The SAML attributes: name and values as text, one value per array item.
    pub fn saml_attributes(&self) -> Vec<(String, Vec<String>)> {
        self.claims()
            .iter()
            .filter(|(key, _)| key.as_str() != "sub" && key.as_str() != "email_verified")
            .map(|(key, value)| (key.clone(), attribute_values(value)))
            .collect()
    }
}

fn attribute_values(value: &Value) -> Vec<String> {
    match value {
        Value::Array(items) => items.iter().flat_map(attribute_values).collect(),
        Value::Null => Vec::new(),
        Value::Object(_) => vec![json::stringify(value)],
        other => vec![other.to_js_string()],
    }
}

fn name_from_email(email: &str) -> String {
    let local = email.split('@').next().unwrap_or(email);
    local
        .split(['.', '_', '-', '+'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            chars
                .next()
                .map(|first| first.to_uppercase().chain(chars).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn split_name(name: &str) -> (String, String) {
    match name.trim().rsplit_once(' ') {
        Some((given, family)) => (given.trim().to_string(), family.trim().to_string()),
        None => (name.trim().to_string(), String::new()),
    }
}

/// The users every instance seeds, before the ones of `--users` and `--user`.
pub fn default_users() -> Vec<User> {
    [
        ("jane.doe@acme.com", "Jane Doe"),
        ("john.doe@acme.com", "John Doe"),
    ]
    .into_iter()
    .map(|(email, name)| User {
        sub: email.to_string(),
        email: email.to_string(),
        name: name.to_string(),
        attributes: Object::new(),
    })
    .collect()
}

/// Reads a seed file: a JSON array of users, or `{ "users": [...] }`.
pub fn read_seed_file(path: &str) -> Result<Vec<User>, String> {
    let text = std::fs::read_to_string(path).map_err(|err| format!("{path}: {err}"))?;
    let value = json::parse(&text).map_err(|err| format!("{path}: {err}"))?;
    let items = match value {
        Value::Array(items) => items,
        Value::Object(object) => match object.get("users") {
            Some(Value::Array(items)) => items.clone(),
            _ => return Err(format!("{path}: expected an array of users")),
        },
        _ => return Err(format!("{path}: expected an array of users")),
    };
    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            User::from_json(item).map_err(|err| format!("{path}: user {}: {err}", index + 1))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_defaults_from_the_email() {
        let user = User::from_email("ada.lovelace@example.com").unwrap();
        assert_eq!(user.sub, "ada.lovelace@example.com");
        assert_eq!(user.name, "Ada Lovelace");
        let claims = user.claims();
        assert_eq!(claims.get_str("given_name"), Some("Ada"));
        assert_eq!(claims.get_str("family_name"), Some("Lovelace"));
        assert!(User::from_json(&json::parse("{}").unwrap()).is_err());
    }

    #[test]
    fn attributes_extend_and_replace_claims() {
        let value =
            json::parse(r#"{"email":"a@b.c","attributes":{"groups":["x","y"],"name":"Al","n":1}}"#)
                .unwrap();
        let user = User::from_json(&value).unwrap();
        assert_eq!(user.claims().get_str("name"), Some("Al"));
        let attributes = user.saml_attributes();
        assert!(attributes.contains(&("groups".to_string(), vec!["x".into(), "y".into()])));
        assert!(attributes.contains(&("n".to_string(), vec!["1".into()])));
        assert!(!attributes.iter().any(|(name, _)| name == "sub"));
    }
}
