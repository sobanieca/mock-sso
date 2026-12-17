//! `--auth`: only requests that carry the secret are answered, every other
//! connection is closed without a word. The secret is the first segment of
//! the path (`/<secret>/oidc/token`), which every URL mock-sso hands out
//! starts with, or the cookie that a request with it sets, for the pages and
//! the API of the user interface. The secret is made once and kept in
//! `~/.mock-sso/auth-secret`, so the URLs an app is set up with stay the same.

use crate::http::{Request, Response};
use std::path::PathBuf;

const FILE: &str = "auth-secret";
pub const COOKIE: &str = "mock-sso-auth";

fn path() -> Option<PathBuf> {
    crate::settings::data_dir().map(|dir| dir.join(FILE))
}

/// The kept secret, if one was made.
pub fn read() -> Option<String> {
    let secret = std::fs::read_to_string(path()?).ok()?;
    let secret = secret.trim();
    (!secret.is_empty()).then(|| secret.to_string())
}

/// The kept secret, or a new one made and kept.
pub fn load_or_generate() -> Result<String, String> {
    if let Some(secret) = read() {
        return Ok(secret);
    }
    let path = path().ok_or("No home directory to keep the auth secret in")?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    }
    let secret = crate::random::hex_id();
    crate::certificate::write_private(&path, &format!("{secret}\n"))?;
    Ok(secret)
}

fn same(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |diff, (x, y)| diff | (x ^ y))
            == 0
}

fn cookie<'a>(request: &'a Request, name: &str) -> Option<&'a str> {
    request
        .header("cookie")?
        .split(';')
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value)
}

/// What a request with `--auth` gets.
pub enum Admission {
    /// No secret: the connection is closed with no answer.
    Refused,
    /// The secret in the cookie: answered as it is.
    Cookie,
    /// The secret in the path, now taken out of it: answered, and the
    /// cookie is set for the pages of the user interface.
    Path,
    /// The bare `/<secret>`: the user interface at `/`, with the cookie.
    Home,
}

/// Takes the secret out of the path of the request.
pub fn admit(request: &mut Request, secret: &str) -> Admission {
    let rest = request.path.strip_prefix('/').unwrap_or(&request.path);
    let (first, rest) = rest
        .split_once('/')
        .map_or((rest, ""), |(first, rest)| (first, rest));
    if same(first, secret) {
        if rest.is_empty() {
            return Admission::Home;
        }
        request.path = format!("/{rest}");
        return Admission::Path;
    }
    match cookie(request, COOKIE).is_some_and(|value| same(value, secret)) {
        true => Admission::Cookie,
        false => Admission::Refused,
    }
}

/// The cookie that lets the browser in on the paths without the secret.
pub fn with_cookie(response: Response, secret: &str, https: bool) -> Response {
    let secure = if https { "; Secure" } else { "" };
    response.header(
        "Set-Cookie",
        format!("{COOKIE}={secret}; Path=/; HttpOnly; SameSite=Lax{secure}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(target: &str, cookie: Option<&str>) -> Request {
        let mut request = Request::new("GET", target, "HTTP/1.1");
        if let Some(cookie) = cookie {
            request
                .headers
                .push(("cookie".to_string(), cookie.to_string()));
        }
        request
    }

    #[test]
    fn admits_the_secret_in_the_path_or_the_cookie() {
        let mut path = request("/s3cret/oidc/token?x=1", None);
        assert!(matches!(admit(&mut path, "s3cret"), Admission::Path));
        assert_eq!(path.path, "/oidc/token");
        assert_eq!(path.raw_query, "x=1");
        assert!(matches!(
            admit(&mut request("/s3cret", None), "s3cret"),
            Admission::Home
        ));
        assert!(matches!(
            admit(&mut request("/s3cret/", None), "s3cret"),
            Admission::Home
        ));
        let mut cookie = request("/api/info", Some("a=b; mock-sso-auth=s3cret"));
        assert!(matches!(admit(&mut cookie, "s3cret"), Admission::Cookie));
        assert_eq!(cookie.path, "/api/info");
        for (target, cookie) in [
            ("/", None),
            ("/oidc/token", None),
            ("/s3cre/oidc/token", None),
            ("/s3cretx/oidc/token", None),
            ("/oidc/s3cret/token", None),
            ("/api/info", Some("mock-sso-auth=s3cre")),
            ("/api/info", Some("other=s3cret")),
        ] {
            assert!(
                matches!(
                    admit(&mut request(target, cookie), "s3cret"),
                    Admission::Refused
                ),
                "{target} {cookie:?}"
            );
        }
    }
}
