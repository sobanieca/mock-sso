//! How a finished sign-in goes back to the app: a redirect of the browser, or
//! a form that the login page posts (OIDC `form_post`, SAML HTTP-POST).

use crate::http::url::encode_component;
use crate::json::{Object, Value};

#[derive(Clone, Debug, PartialEq)]
pub enum Delivery {
    Redirect(String),
    Post {
        action: String,
        fields: Vec<(String, String)>,
    },
}

pub fn encode_pairs(pairs: &[(String, String)]) -> String {
    pairs
        .iter()
        .map(|(name, value)| format!("{}={}", encode_component(name), encode_component(value)))
        .collect::<Vec<_>>()
        .join("&")
}

/// Adds the pairs to the query of `url`, before its fragment.
pub fn with_query(url: &str, pairs: &[(String, String)]) -> String {
    if pairs.is_empty() {
        return url.to_string();
    }
    let (base, fragment) = match url.split_once('#') {
        Some((base, fragment)) => (base, Some(fragment)),
        None => (url, None),
    };
    let separator = if !base.contains('?') {
        "?"
    } else if base.ends_with('?') || base.ends_with('&') {
        ""
    } else {
        "&"
    };
    let mut out = format!("{base}{separator}{}", encode_pairs(pairs));
    if let Some(fragment) = fragment {
        out.push('#');
        out.push_str(fragment);
    }
    out
}

/// Puts the pairs in the fragment of `url`, replacing a fragment it had.
pub fn with_fragment(url: &str, pairs: &[(String, String)]) -> String {
    let base = url.split_once('#').map_or(url, |(base, _)| base);
    format!("{base}#{}", encode_pairs(pairs))
}

impl Delivery {
    pub fn to_json(&self) -> Object {
        match self {
            Delivery::Redirect(url) => crate::object! { "redirect" => url },
            Delivery::Post { action, fields } => {
                let mut values = Object::new();
                for (name, value) in fields {
                    values.insert(name.clone(), value.clone());
                }
                crate::object! {
                    "post" => Value::Object(crate::object! { "action" => action, "fields" => values }),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(items: &[(&str, &str)]) -> Vec<(String, String)> {
        items
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect()
    }

    #[test]
    fn adds_parameters_to_urls() {
        let code = pairs(&[("code", "a b"), ("state", "x&y")]);
        assert_eq!(
            with_query("https://app/cb", &code),
            "https://app/cb?code=a%20b&state=x%26y"
        );
        assert_eq!(
            with_query("https://app/cb?x=1#top", &code),
            "https://app/cb?x=1&code=a%20b&state=x%26y#top"
        );
        assert_eq!(
            with_fragment("https://app/cb#old", &code),
            "https://app/cb#code=a%20b&state=x%26y"
        );
    }
}
