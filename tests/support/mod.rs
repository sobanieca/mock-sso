//! Test harness: starts the compiled `mock-sso` with an isolated home and
//! talks to it over plain HTTP/1.1.

#![allow(dead_code)]

#[path = "../../src/base64.rs"]
pub mod base64;
#[path = "../../src/json.rs"]
pub mod json;

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// A fresh, empty directory in the system temporary directory.
pub fn temp_dir(name: &str) -> PathBuf {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join("mock-sso-tests").join(format!(
        "{name}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("failed to clear temp dir");
    }
    std::fs::create_dir_all(&dir).expect("failed to create temp dir");
    dir
}

pub fn command(home: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_mock-sso"));
    command
        .current_dir(home)
        .env("HOME", home)
        .env("MOCK_SSO_NO_UPDATE_CHECK", "1")
        .env("NO_COLOR", "1")
        .stdin(Stdio::null());
    command
}

pub fn run(home: &Path, args: &[&str]) -> Output {
    command(home)
        .args(args)
        .output()
        .expect("failed to run mock-sso")
}

pub fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .map(|address| address.port())
        .expect("no free port")
}

/// One home for every server of the test run, with the signing key made
/// once: key generation is the slow part of a start.
fn shared_home() -> &'static Path {
    static HOME: OnceLock<PathBuf> = OnceLock::new();
    HOME.get_or_init(|| {
        let home = temp_dir("home");
        drop(Server::spawn(&home, &[]));
        assert!(
            home.join(".mock-sso/signing-key.pem").exists(),
            "the first start makes the key"
        );
        home
    })
}

pub struct Server {
    child: Child,
    pub port: u16,
    pub home: PathBuf,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Server {
    fn spawn(home: &Path, args: &[&str]) -> Server {
        let port = free_port();
        let port_args = ["--port".to_string(), port.to_string()];
        let args: Vec<&str> = port_args
            .iter()
            .map(String::as_str)
            .chain(args.iter().copied())
            .collect();
        Server::launch(home, port, &args)
    }

    /// Starts mock-sso with exactly these arguments and waits for `port`.
    pub fn launch(home: &Path, port: u16, args: &[&str]) -> Server {
        let child = command(home)
            .args(args)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("failed to start mock-sso");
        let server = Server {
            child,
            port,
            home: home.to_path_buf(),
        };
        let deadline = Instant::now() + Duration::from_secs(60);
        while !server.is_ready() {
            assert!(Instant::now() < deadline, "mock-sso did not start");
            std::thread::sleep(Duration::from_millis(20));
        }
        server
    }

    /// The secret of `--auth`, once a start with it made one.
    pub fn auth_secret(&self) -> Option<String> {
        std::fs::read_to_string(self.home.join(".mock-sso/auth-secret"))
            .ok()
            .map(|secret| secret.trim().to_string())
    }

    /// Answers once the key is loaded: the port is bound before that.
    fn is_ready(&self) -> bool {
        let Ok(mut stream) = TcpStream::connect(("127.0.0.1", self.port)) else {
            return false;
        };
        let cookie = self
            .auth_secret()
            .map(|secret| format!("Cookie: mock-sso-auth={secret}\r\n"))
            .unwrap_or_default();
        let request = format!(
            "GET /api/info HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n{cookie}\r\n"
        );
        let mut raw = Vec::new();
        stream.write_all(request.as_bytes()).is_ok()
            && stream.read_to_end(&mut raw).is_ok()
            && raw.starts_with(b"HTTP/1.1 200")
    }

    pub fn start(args: &[&str]) -> Server {
        Server::spawn(shared_home(), args)
    }

    /// A start in a home of its own, with the signing key of the shared one.
    pub fn start_in(home: &Path, args: &[&str]) -> Server {
        let keys = shared_home().join(".mock-sso");
        std::fs::create_dir_all(home.join(".mock-sso")).expect("mock-sso folder");
        for file in ["signing-key.pem", "certificate.pem"] {
            std::fs::copy(keys.join(file), home.join(".mock-sso").join(file)).expect("copy key");
        }
        Server::spawn(home, args)
    }

    pub fn base_url(&self) -> String {
        format!("http://localhost:{}", self.port)
    }

    pub fn request(
        &self,
        method: &str,
        target: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> Response {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).expect("connect");
        stream
            .set_read_timeout(Some(Duration::from_secs(30)))
            .expect("timeout");
        let mut head = format!(
            "{method} {target} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nContent-Length: {}\r\n",
            body.len()
        );
        for (name, value) in headers {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        head.push_str("\r\n");
        stream.write_all(head.as_bytes()).expect("write head");
        stream.write_all(body).expect("write body");
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).expect("read response");
        Response::parse(&raw)
    }

    pub fn get(&self, target: &str) -> Response {
        self.request("GET", target, &[], b"")
    }

    pub fn post_json(&self, target: &str, body: &str) -> Response {
        self.request(
            "POST",
            target,
            &[("Content-Type", "application/json")],
            body.as_bytes(),
        )
    }

    pub fn post_form(&self, target: &str, pairs: &[(&str, &str)]) -> Response {
        let body = pairs
            .iter()
            .map(|(name, value)| format!("{}={}", encode(name), encode(value)))
            .collect::<Vec<_>>()
            .join("&");
        self.request(
            "POST",
            target,
            &[("Content-Type", "application/x-www-form-urlencoded")],
            body.as_bytes(),
        )
    }

    /// Finishes the sign-in that `location` (`/login?request=<id>`) hands to
    /// the login page, as the page does.
    pub fn finish(&self, location: &str, body: &str) -> json::Object {
        let id = location
            .split_once("request=")
            .map(|(_, id)| id)
            .expect("a login page");
        let response = self.post_json(&format!("/api/logins/{id}"), body);
        assert_eq!(response.status, 200, "{}", response.text());
        response.json()
    }
}

pub fn encode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// The first value of a query (or fragment) parameter of a URL.
pub fn param(url: &str, name: &str) -> Option<String> {
    let query = url.split_once(['?', '#']).map(|(_, query)| query)?;
    query.split(['&', '#']).find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        (key == name).then(|| decode(value))
    })
}

fn decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).expect("hex");
            out.push(u8::from_str_radix(hex, 16).expect("hex"));
            index += 3;
        } else {
            out.push(if bytes[index] == b'+' {
                b' '
            } else {
                bytes[index]
            });
            index += 1;
        }
    }
    String::from_utf8(out).expect("utf-8")
}

pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

impl Response {
    fn parse(raw: &[u8]) -> Response {
        let head_end = find(raw, b"\r\n\r\n").expect("response head");
        let head = String::from_utf8_lossy(&raw[..head_end]);
        let mut lines = head.split("\r\n");
        let status = lines
            .next()
            .and_then(|line| line.split(' ').nth(1))
            .and_then(|code| code.parse().ok())
            .expect("status");
        let headers = lines
            .filter_map(|line| line.split_once(':'))
            .map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim().to_string()))
            .collect();
        Response {
            status,
            headers,
            body: raw[head_end + 4..].to_vec(),
        }
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    pub fn location(&self) -> &str {
        self.header("location").expect("a redirect")
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    pub fn json(&self) -> json::Object {
        match json::parse(&self.text()).expect("a JSON body") {
            json::Value::Object(object) => object,
            other => panic!("expected an object, got {other:?}"),
        }
    }
}

/// A string at a path of nested objects: `get(&object, &["post", "action"])`.
pub fn get<'a>(object: &'a json::Object, path: &[&str]) -> &'a str {
    let (last, parents) = path.split_last().expect("a path");
    let mut current = object;
    for key in parents {
        current = match current.get(key) {
            Some(json::Value::Object(inner)) => inner,
            other => panic!("{key} is not an object: {other:?}"),
        };
    }
    current
        .get_str(last)
        .unwrap_or_else(|| panic!("{last} is not a string in {current:?}"))
}
