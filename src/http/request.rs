use super::url;
use crate::json;

pub struct Request {
    pub method: String,
    /// The path and query as the client sent them.
    pub target: String,
    /// The decoded path, e.g. `/docs/a b.md`.
    pub path: String,
    /// The query string without the leading `?`.
    pub raw_query: String,
    pub version: String,
    /// Header names are lower case.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    pub fn new(method: &str, target: &str, version: &str) -> Request {
        let (raw_path, raw_query) = target.split_once('?').unwrap_or((target, ""));
        Request {
            method: method.to_string(),
            target: target.to_string(),
            path: url::decode_path(raw_path),
            raw_query: raw_query.to_string(),
            version: version.to_string(),
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    /// The first value of a query parameter, `Some("")` for `?name`.
    pub fn query(&self, name: &str) -> Option<String> {
        url::parse_form(&self.raw_query)
            .into_iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value)
    }

    /// A query parameter that is present and not empty.
    pub fn query_value(&self, name: &str) -> Option<String> {
        self.query(name).filter(|value| !value.is_empty())
    }

    pub fn keep_alive(&self) -> bool {
        let connection = self.header("connection").unwrap_or_default();
        let has_token = |token: &str| {
            connection
                .split(',')
                .any(|part| part.trim().eq_ignore_ascii_case(token))
        };
        if self.version == "HTTP/1.0" {
            has_token("keep-alive")
        } else {
            !has_token("close")
        }
    }

    /// The body parsed as a JSON object.
    pub fn json(&self) -> Result<json::Object, String> {
        let text = std::str::from_utf8(&self.body).map_err(|err| err.to_string())?;
        match json::parse(text)? {
            json::Value::Object(object) => Ok(object),
            _ => Err("Expected a JSON object".to_string()),
        }
    }

    /// The body as `application/x-www-form-urlencoded` pairs.
    pub fn form(&self) -> Vec<(String, String)> {
        url::parse_form(&String::from_utf8_lossy(&self.body))
    }

    /// The first value of a form field of the body, else of the query.
    pub fn param(&self, name: &str) -> Option<String> {
        let from_body = if self.method == "POST" {
            self.form()
                .into_iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value)
        } else {
            None
        };
        from_body.or_else(|| self.query(name))
    }

    /// A parameter that is present and not empty.
    pub fn param_value(&self, name: &str) -> Option<String> {
        self.param(name).filter(|value| !value.is_empty())
    }
}
