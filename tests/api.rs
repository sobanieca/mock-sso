//! Runs the compiled binary and signs in over OpenID Connect and SAML, as an
//! app and the login page would.

mod support;

use rsa::PublicKey;
use rsa::pkcs8::DecodePublicKey;
use rsa::sha2::{Digest, Sha256};
use std::io::Write;
use support::{Server, base64, encode, get, json, param, run, temp_dir};

const USER: &str = r#"{"user":{"email":"ada.lovelace@example.com","name":"Ada Lovelace","attributes":{"groups":["admins","devs"],"department":"R&D <lab>"}}}"#;

fn public_key(server: &Server) -> PublicKey {
    let info = server.get("/api/info").json();
    let pem = get(&info, &["oidc", "publicKey"]);
    let body: String = pem
        .lines()
        .filter(|line| !line.starts_with("-----"))
        .collect();
    PublicKey::from_public_key_der(&base64::decode(&body).unwrap()).unwrap()
}

/// The claims of a JWT whose RS256 signature verifies with `key`.
fn verified_claims(key: &PublicKey, token: &str) -> json::Object {
    let parts: Vec<&str> = token.split('.').collect();
    assert_eq!(parts.len(), 3, "a JWT");
    let signing_input = format!("{}.{}", parts[0], parts[1]);
    key.pkcs1v15_verify::<Sha256>(signing_input.as_bytes(), &base64::decode(parts[2]).unwrap())
        .expect("the signature verifies");
    let payload = String::from_utf8(base64::decode(parts[1]).unwrap()).unwrap();
    match json::parse(&payload).unwrap() {
        json::Value::Object(claims) => claims,
        _ => panic!("claims are an object"),
    }
}

fn pkce_challenge(verifier: &str) -> String {
    base64::encode_url(&Sha256::digest(verifier.as_bytes()))
}

#[test]
fn prints_help_version_and_skill() {
    let home = temp_dir("cli");
    let help = run(&home, &["--help"]);
    assert!(String::from_utf8_lossy(&help.stdout).contains("--tunnel <url>"));
    let version = run(&home, &["--version"]);
    assert_eq!(
        String::from_utf8_lossy(&version.stdout).trim(),
        format!("mock-sso {}", env!("CARGO_PKG_VERSION"))
    );
    let skill = String::from_utf8_lossy(&run(&home, &["skill"]).stdout).into_owned();
    assert!(skill.starts_with("# mock-sso"), "no front matter: {skill}");
    assert!(skill.contains("/api/logins/"));
    let wrong = run(&home, &["--nope"]);
    assert!(!wrong.status.success());
    assert!(String::from_utf8_lossy(&wrong.stderr).contains("Unknown option '--nope'"));
}

#[test]
fn skill_init_writes_the_skill_in_the_repository() {
    let home = temp_dir("skill");
    let repository = home.join("project");
    std::fs::create_dir_all(repository.join(".git")).unwrap();
    std::fs::create_dir_all(repository.join("src")).unwrap();
    let output = support::command(&home)
        .current_dir(repository.join("src"))
        .args(["skill", "--init"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    for path in [
        ".claude/skills/mock-sso/SKILL.md",
        ".agents/skills/mock-sso/SKILL.md",
    ] {
        let content = std::fs::read_to_string(repository.join(path)).unwrap();
        assert!(content.starts_with("---\nname: mock-sso\n"));
    }
    let again = support::command(&home)
        .current_dir(&repository)
        .args(["skill", "--init"])
        .output()
        .unwrap();
    assert!(!again.status.success(), "an existing skill is kept");
}

#[test]
fn keeps_the_signing_key_between_runs() {
    let first = Server::start(&[]);
    let second = Server::start(&[]);
    assert_eq!(
        first.get("/oidc/jwks").text(),
        second.get("/oidc/jwks").text()
    );
}

#[test]
fn a_busy_port_is_reported() {
    let server = Server::start(&[]);
    let output = run(&server.home, &["-p", &server.port.to_string()]);
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains(&format!("Failed to listen on port {}", server.port))
    );
}

#[test]
fn discovery_and_metadata_use_the_tunnel_url() {
    let server = Server::start(&["--tunnel", "https://sso.example.dev/"]);
    let discovery = server.get("/.well-known/openid-configuration").json();
    assert_eq!(get(&discovery, &["issuer"]), "https://sso.example.dev");
    assert_eq!(
        get(&discovery, &["token_endpoint"]),
        "https://sso.example.dev/oidc/token"
    );
    let metadata = server.get("/saml/metadata").text();
    assert!(metadata.contains(r#"entityID="https://sso.example.dev/saml/metadata""#));
    assert!(metadata.contains(r#"Location="https://sso.example.dev/saml/sso""#));
    let info = server.get("/api/info").json();
    assert_eq!(info.get("tunnel"), Some(&json::Value::Bool(true)));
    let login = server.get("/oidc/authorize?client_id=a&redirect_uri=https://app.example.com/cb");
    assert!(
        login.location().starts_with("/login?request="),
        "the login page stays on the address the browser used"
    );
}

#[test]
fn serves_seeded_users() {
    let dir = temp_dir("seed");
    let file = dir.join("users.json");
    std::fs::File::create(&file)
        .unwrap()
        .write_all(br#"[{"email":"grace@example.com","name":"Grace Hopper","attributes":{"groups":["navy"]}}]"#)
        .unwrap();
    let server = Server::start(&[
        "--users",
        file.to_str().unwrap(),
        "-u",
        "alan.turing@example.com",
    ]);
    let info = server.get("/api/info").text();
    assert!(info.contains(r#"{"sub":"grace@example.com","email":"grace@example.com","name":"Grace Hopper","attributes":{"groups":["navy"]}}"#), "{info}");
    assert!(info.contains(r#""name":"Alan Turing""#), "{info}");

    std::fs::write(&file, r#"[{"name":"No Email"}]"#).unwrap();
    let output = run(&dir, &["--users", file.to_str().unwrap()]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("user 1: A user needs an email"));
}

#[test]
fn signs_in_with_the_code_flow_and_pkce() {
    let server = Server::start(&[]);
    let key = public_key(&server);
    let verifier = "a-verifier-long-enough-for-pkce-0123456789";
    let redirect_uri = "http://localhost:3000/callback";
    let authorize = format!(
        "/oidc/authorize?client_id=shop&redirect_uri={}&response_type=code&scope=openid%20email&state=s1&nonce=n1&code_challenge={}&code_challenge_method=S256",
        encode(redirect_uri),
        pkce_challenge(verifier)
    );
    let login = server.get(&authorize);
    assert_eq!(login.status, 302);
    let id = login.location().trim_start_matches("/login?request=");
    let shown = server.get(&format!("/api/logins/{id}")).json();
    assert_eq!(get(&shown, &["protocol"]), "oidc");
    assert_eq!(get(&shown, &["app"]), "shop");

    let delivery = server.finish(login.location(), USER);
    let callback = get(&delivery, &["redirect"]);
    assert!(callback.starts_with("http://localhost:3000/callback?code="));
    assert_eq!(param(callback, "state").as_deref(), Some("s1"));
    let code = param(callback, "code").unwrap();

    let tokens = server
        .post_form(
            "/oidc/token",
            &[
                ("grant_type", "authorization_code"),
                ("code", &code),
                ("redirect_uri", redirect_uri),
                ("client_id", "shop"),
                ("code_verifier", verifier),
            ],
        )
        .json();
    let id_token = verified_claims(&key, get(&tokens, &["id_token"]));
    assert_eq!(get(&id_token, &["iss"]), server.base_url());
    assert_eq!(get(&id_token, &["aud"]), "shop");
    assert_eq!(get(&id_token, &["nonce"]), "n1");
    assert_eq!(get(&id_token, &["sub"]), "ada.lovelace@example.com");
    assert_eq!(get(&id_token, &["department"]), "R&D <lab>");

    let access_token = get(&tokens, &["access_token"]);
    let userinfo = server.request(
        "GET",
        "/oidc/userinfo",
        &[("Authorization", &format!("Bearer {access_token}"))],
        b"",
    );
    assert_eq!(userinfo.status, 200);
    assert!(userinfo.text().contains(r#""groups":["admins","devs"]"#));

    let reused = server.post_form(
        "/oidc/token",
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("code_verifier", verifier),
        ],
    );
    assert_eq!(reused.status, 400, "a code works once");

    let refreshed = server
        .post_form(
            "/oidc/token",
            &[
                ("grant_type", "refresh_token"),
                ("refresh_token", get(&tokens, &["refresh_token"])),
            ],
        )
        .json();
    verified_claims(&key, get(&refreshed, &["id_token"]));
}

#[test]
fn refuses_a_wrong_pkce_verifier() {
    let server = Server::start(&[]);
    let login = server.get(&format!(
        "/oidc/authorize?client_id=a&redirect_uri=http://localhost/cb&code_challenge={}&code_challenge_method=S256",
        pkce_challenge("right")
    ));
    let delivery = server.finish(login.location(), USER);
    let code = param(get(&delivery, &["redirect"]), "code").unwrap();
    let response = server.post_form(
        "/oidc/token",
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("code_verifier", "wrong"),
        ],
    );
    assert_eq!(response.status, 400);
    assert!(response.text().contains("code_verifier does not match"));
}

#[test]
fn cancelled_and_invalid_requests_go_back() {
    let server = Server::start(&[]);
    let login = server.get("/oidc/authorize?client_id=a&redirect_uri=http://localhost/cb&state=x");
    let delivery = server.finish(login.location(), r#"{"cancel":true}"#);
    assert_eq!(
        get(&delivery, &["redirect"]),
        "http://localhost/cb?error=access_denied&error_description=The%20sign-in%20was%20cancelled%20on%20the%20login%20page&state=x"
    );
    let missing = server.get("/oidc/authorize?client_id=a");
    assert!(missing.location().starts_with("/error?message="));
    let unsupported = server
        .get("/oidc/authorize?client_id=a&redirect_uri=http://localhost/cb&response_type=magic");
    assert!(
        unsupported
            .location()
            .contains("error=unsupported_response_type")
    );
    let silent =
        server.get("/oidc/authorize?client_id=a&redirect_uri=http://localhost/cb&prompt=none");
    assert!(silent.location().contains("error=login_required"));
}

/// Checks the enveloped signature of `element` (the outermost `name` element
/// of `xml`): the digest of the element without its signature, and the RSA
/// signature of the canonical `SignedInfo`.
fn verify_signature(key: &PublicKey, xml: &str, name: &str) {
    let start = xml.find(&format!("<{name} ")).expect("the element");
    let end = xml.rfind(&format!("</{name}>")).expect("the end tag") + name.len() + 3;
    let element = &xml[start..end];
    let signature_start = element.find("<ds:Signature ").expect("a signature");
    let signature_end = element.find("</ds:Signature>").unwrap() + "</ds:Signature>".len();
    let signature = &element[signature_start..signature_end];
    let unsigned = format!(
        "{}{}",
        &element[..signature_start],
        &element[signature_end..]
    );
    let between = |open: &str, close: &str| {
        let from = signature.find(open).unwrap() + open.len();
        let to = signature[from..].find(close).unwrap() + from;
        signature[from..to].to_string()
    };
    assert_eq!(
        between("<ds:DigestValue>", "</ds:DigestValue>"),
        base64::encode(&Sha256::digest(unsigned.as_bytes()))
    );
    let signed_info = format!(
        r#"<ds:SignedInfo xmlns:ds="http://www.w3.org/2000/09/xmldsig#">{}</ds:SignedInfo>"#,
        between("<ds:SignedInfo>", "</ds:SignedInfo>")
    );
    let value = base64::decode(&between("<ds:SignatureValue>", "</ds:SignatureValue>")).unwrap();
    key.pkcs1v15_verify::<Sha256>(signed_info.as_bytes(), &value)
        .expect("the SAML signature verifies");
}

fn deflate(text: &str) -> Vec<u8> {
    let mut encoder =
        flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(text.as_bytes()).unwrap();
    encoder.finish().unwrap()
}

#[test]
fn signs_in_with_saml_over_the_redirect_binding() {
    let server = Server::start(&[]);
    let key = public_key(&server);
    let request = r#"<samlp:AuthnRequest xmlns:samlp="urn:oasis:names:tc:SAML:2.0:protocol" ID="_req1" Version="2.0" AssertionConsumerServiceURL="https://sp.example.com/acs?a=1&amp;b=2"><saml:Issuer xmlns:saml="urn:oasis:names:tc:SAML:2.0:assertion">urn:sp</saml:Issuer></samlp:AuthnRequest>"#;
    let login = server.get(&format!(
        "/saml/sso?SAMLRequest={}&RelayState=back%20here",
        encode(&base64::encode(&deflate(request)))
    ));
    assert!(
        login.location().starts_with("/login?request="),
        "{}",
        login.text()
    );
    let delivery = server.finish(login.location(), USER);
    assert_eq!(
        get(&delivery, &["post", "action"]),
        "https://sp.example.com/acs?a=1&b=2"
    );
    assert_eq!(
        get(&delivery, &["post", "fields", "RelayState"]),
        "back here"
    );
    let response = String::from_utf8(
        base64::decode(get(&delivery, &["post", "fields", "SAMLResponse"])).unwrap(),
    )
    .unwrap();
    assert!(response.contains(r#"Destination="https://sp.example.com/acs?a=1&amp;b=2""#));
    assert!(response.contains(r#"InResponseTo="_req1""#));
    assert!(response.contains("<saml:Audience>urn:sp</saml:Audience>"));
    assert!(response.contains(r#"<saml:NameID Format="urn:oasis:names:tc:SAML:1.1:nameid-format:emailAddress">ada.lovelace@example.com</saml:NameID>"#));
    assert!(response.contains(r#"<saml:Attribute Name="groups" NameFormat="urn:oasis:names:tc:SAML:2.0:attrname-format:basic"><saml:AttributeValue>admins</saml:AttributeValue><saml:AttributeValue>devs</saml:AttributeValue></saml:Attribute>"#));
    assert!(response.contains("<saml:AttributeValue>R&amp;D &lt;lab&gt;</saml:AttributeValue>"));
    verify_signature(&key, &response, "samlp:Response");
    verify_signature(&key, &response, "saml:Assertion");
}

#[test]
fn signs_in_with_saml_from_the_identity_provider() {
    let server = Server::start(&[]);
    let key = public_key(&server);
    let login = server.get("/saml/idp-initiated?acs=https://sp.example.com/acs&audience=urn:sp");
    let delivery = server.finish(login.location(), USER);
    let response = String::from_utf8(
        base64::decode(get(&delivery, &["post", "fields", "SAMLResponse"])).unwrap(),
    )
    .unwrap();
    assert!(!response.contains("InResponseTo"));
    verify_signature(&key, &response, "samlp:Response");

    let cancelled = server.get("/saml/idp-initiated?acs=https://sp.example.com/acs");
    let delivery = server.finish(cancelled.location(), r#"{"cancel":true}"#);
    let response = String::from_utf8(
        base64::decode(get(&delivery, &["post", "fields", "SAMLResponse"])).unwrap(),
    )
    .unwrap();
    assert!(response.contains("urn:oasis:names:tc:SAML:2.0:status:AuthnFailed"));
    verify_signature(&key, &response, "samlp:Response");
}

#[test]
fn starts_an_oidc_sign_in_from_the_identity_provider() {
    let server = Server::start(&[]);
    let initiated = server.get(
        "/oidc/initiate-login?initiate_login_uri=https://app.example.com/login%3Fa%3D1&login_hint=ada%40example.com&target_link_uri=https://app.example.com/orders",
    );
    assert_eq!(initiated.status, 302);
    assert_eq!(
        initiated.location(),
        format!(
            "https://app.example.com/login?a=1&iss={}&login_hint=ada%40example.com&target_link_uri=https%3A%2F%2Fapp.example.com%2Forders",
            encode(&server.base_url())
        )
    );
    let missing = server.get("/oidc/initiate-login");
    assert!(missing.location().starts_with("/error?message="));
    let relative = server.get("/oidc/initiate-login?initiate_login_uri=/login");
    assert!(relative.location().starts_with("/error?message="));

    let login = server.get(
        "/oidc/authorize?client_id=a&redirect_uri=http://localhost/cb&login_hint=ada%40example.com",
    );
    let id = login.location().split_once("request=").unwrap().1;
    let request = server.get(&format!("/api/logins/{id}")).json();
    assert_eq!(get(&request, &["loginHint"]), "ada@example.com");
}

#[test]
fn the_acs_query_replaces_a_missing_address() {
    let server = Server::start(&[]);
    let request = r#"<samlp:AuthnRequest xmlns:samlp="urn:oasis:names:tc:SAML:2.0:protocol" ID="_r"><saml:Issuer xmlns:saml="urn:oasis:names:tc:SAML:2.0:assertion">urn:sp</saml:Issuer></samlp:AuthnRequest>"#;
    let encoded = encode(&base64::encode(&deflate(request)));
    let refused = server.get(&format!("/saml/sso?SAMLRequest={encoded}"));
    assert!(refused.location().contains("AssertionConsumerServiceURL"));
    let login = server.get(&format!(
        "/saml/sso?acs={}&SAMLRequest={encoded}",
        encode("https://sp.example.com/acs")
    ));
    let delivery = server.finish(login.location(), USER);
    assert_eq!(
        get(&delivery, &["post", "action"]),
        "https://sp.example.com/acs"
    );
}

#[test]
fn a_sign_in_is_finished_once() {
    let server = Server::start(&[]);
    let login = server.get("/oidc/authorize?client_id=a&redirect_uri=http://localhost/cb");
    server.finish(login.location(), USER);
    let id = login.location().trim_start_matches("/login?request=");
    assert_eq!(
        server.post_json(&format!("/api/logins/{id}"), USER).status,
        404
    );
    assert_eq!(server.get(&format!("/api/logins/{id}")).status, 404);
    let bad = server.get("/oidc/authorize?client_id=a&redirect_uri=http://localhost/cb");
    let id = bad.location().trim_start_matches("/login?request=");
    assert_eq!(
        server
            .post_json(&format!("/api/logins/{id}"), r#"{"user":{}}"#)
            .status,
        400
    );
}

#[test]
fn serves_the_user_interface_for_every_page() {
    let server = Server::start(&[]);
    for page in ["/", "/login?request=x", "/users", "/playground"] {
        let response = server.get(page);
        assert!(
            response.status == 200 || response.status == 503,
            "{page}: {}",
            response.status
        );
    }
    assert_eq!(server.get("/missing.js").status, 404);
    let preflight = server.request("OPTIONS", "/oidc/token", &[], b"");
    assert_eq!(preflight.status, 204);
    assert_eq!(preflight.header("access-control-allow-origin"), Some("*"));
}

#[test]
fn returns_the_error_chosen_on_the_login_page() {
    let server = Server::start(&[]);
    let key = public_key(&server);
    let login = server.get("/oidc/authorize?client_id=a&redirect_uri=http://localhost/cb&state=s");
    let delivery = server.finish(
        login.location(),
        r#"{"error":{"code":"consent_required","message":"Ask again"}}"#,
    );
    assert_eq!(
        get(&delivery, &["redirect"]),
        "http://localhost/cb?error=consent_required&error_description=Ask%20again&state=s"
    );
    let login = server.get("/oidc/authorize?client_id=a&redirect_uri=http://localhost/cb");
    let id = login.location().trim_start_matches("/login?request=");
    let invalid = server.post_json(
        &format!("/api/logins/{id}"),
        r#"{"error":{"code":"bad\"code"}}"#,
    );
    assert_eq!(invalid.status, 400);

    let login = server.get("/saml/idp-initiated?acs=https://sp.example.com/acs");
    let delivery = server.finish(
        login.location(),
        r#"{"error":{"code":"RequestDenied","message":"No <access>"}}"#,
    );
    let response = String::from_utf8(
        base64::decode(get(&delivery, &["post", "fields", "SAMLResponse"])).unwrap(),
    )
    .unwrap();
    assert!(response.contains(r#"<samlp:Status><samlp:StatusCode Value="urn:oasis:names:tc:SAML:2.0:status:Responder"><samlp:StatusCode Value="urn:oasis:names:tc:SAML:2.0:status:RequestDenied"></samlp:StatusCode></samlp:StatusCode><samlp:StatusMessage>No &lt;access&gt;</samlp:StatusMessage></samlp:Status>"#), "{response}");
    assert!(!response.contains("<saml:Assertion"));
    verify_signature(&key, &response, "samlp:Response");
}

/// Changes the object at `key` of `parent`.
fn change(parent: &mut json::Object, key: &str, edit: impl FnOnce(&mut json::Object)) {
    let mut inner = match parent.get(key) {
        Some(json::Value::Object(inner)) => inner.clone(),
        other => panic!("{key} is not an object: {other:?}"),
    };
    edit(&mut inner);
    parent.insert(key, inner);
}

/// Asks for the draft of `body` and sends it back after `edit`.
fn send_edited(
    server: &Server,
    location: &str,
    body: &str,
    edit: impl FnOnce(&mut json::Object),
) -> support::Response {
    let id = location.trim_start_matches("/login?request=");
    let with_draft = format!("{},\"draft\":true}}", body.strip_suffix('}').unwrap());
    let mut send = server
        .post_json(&format!("/api/logins/{id}"), &with_draft)
        .json();
    change(&mut send, "draft", edit);
    let draft = send.get("draft").cloned().unwrap();
    let mut send = json::Object::new();
    send.insert("response", draft);
    server.post_json(
        &format!("/api/logins/{id}"),
        &json::stringify(&json::Value::Object(send)),
    )
}

#[test]
fn sends_an_oidc_response_edited_on_the_login_page() {
    let server = Server::start(&[]);
    let key = public_key(&server);
    let login = server.get(
        "/oidc/authorize?client_id=shop&redirect_uri=http://localhost/cb&scope=openid&state=s1&nonce=n1",
    );
    let sent = send_edited(&server, login.location(), USER, |draft| {
        assert_eq!(get(draft, &["redirectUri"]), "http://localhost/cb");
        assert_eq!(get(draft, &["params", "state"]), "s1");
        assert_eq!(
            get(draft, &["token", "body", "id_token", "nonce"]),
            "n1",
            "the claims are shown, not the token"
        );
        change(draft, "params", |params| params.insert("state", "edited"));
        change(draft, "token", |token| {
            change(token, "body", |body| {
                body.insert("refresh_token", "my-refresh-token");
                body.insert("extra", "field");
                change(body, "id_token", |claims| {
                    claims.insert("email", "grace@example.com")
                });
            })
        });
    });
    assert_eq!(sent.status, 200, "{}", sent.text());
    let callback = get(&sent.json(), &["redirect"]).to_string();
    assert_eq!(param(&callback, "state").as_deref(), Some("edited"));
    let code = param(&callback, "code").unwrap();
    let tokens = server
        .post_form(
            "/oidc/token",
            &[("grant_type", "authorization_code"), ("code", &code)],
        )
        .json();
    assert_eq!(get(&tokens, &["extra"]), "field");
    let id_token = verified_claims(&key, get(&tokens, &["id_token"]));
    assert_eq!(get(&id_token, &["email"]), "grace@example.com");
    assert_eq!(
        get(&id_token, &["at_hash"]),
        base64::encode_url(&Sha256::digest(get(&tokens, &["access_token"]).as_bytes())[..16])
    );
    let refreshed = server.post_form(
        "/oidc/token",
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", "my-refresh-token"),
        ],
    );
    assert_eq!(refreshed.status, 200, "the edited refresh token works");

    let login = server.get("/oidc/authorize?client_id=shop&redirect_uri=http://localhost/cb");
    let failed = send_edited(&server, login.location(), USER, |draft| {
        draft.insert("redirectUri", "not a url");
    });
    assert_eq!(failed.status, 400);
    let sent = send_edited(&server, login.location(), USER, |draft| {
        change(draft, "token", |token| {
            token.insert("status", 503u32);
            let mut body = json::Object::new();
            body.insert("error", "temporarily_unavailable");
            token.insert("body", body);
        });
    });
    assert_eq!(sent.status, 200, "a refused edit keeps the sign-in");
    let code = param(get(&sent.json(), &["redirect"]), "code").unwrap();
    let token = server.post_form(
        "/oidc/token",
        &[("grant_type", "authorization_code"), ("code", &code)],
    );
    assert_eq!(token.status, 503);
    assert_eq!(token.text(), r#"{"error":"temporarily_unavailable"}"#);
}

#[test]
fn sends_a_saml_response_edited_on_the_login_page() {
    let server = Server::start(&[]);
    let key = public_key(&server);
    let login = server.get("/saml/idp-initiated?acs=https://sp.example.com/acs&audience=urn:sp");
    let sent = send_edited(&server, login.location(), USER, |draft| {
        let xml = get(draft, &["xml"]);
        assert!(xml.contains("\n  <saml:Assertion "), "indented: {xml}");
        assert!(!xml.contains("Signature"), "unsigned: {xml}");
        let edited = xml
            .replace(
                ">ada.lovelace@example.com</saml:NameID>",
                ">grace@example.com</saml:NameID>",
            )
            .replace(
                "<saml:AttributeStatement>",
                r#"<saml:AttributeStatement><saml:Attribute NameFormat="urn:x" Name="role"><saml:AttributeValue/></saml:Attribute>"#,
            );
        draft.insert("xml", edited);
        draft.insert("relayState", "edited");
    });
    assert_eq!(sent.status, 200, "{}", sent.text());
    let delivery = sent.json();
    assert_eq!(get(&delivery, &["post", "fields", "RelayState"]), "edited");
    let response = String::from_utf8(
        base64::decode(get(&delivery, &["post", "fields", "SAMLResponse"])).unwrap(),
    )
    .unwrap();
    assert!(!response.contains('\n'), "the indentation is dropped");
    assert!(response.contains(">grace@example.com</saml:NameID>"));
    assert!(response.contains(r#"<saml:Attribute Name="role" NameFormat="urn:x"><saml:AttributeValue></saml:AttributeValue></saml:Attribute>"#));
    verify_signature(&key, &response, "samlp:Response");
    verify_signature(&key, &response, "saml:Assertion");

    let login = server.get("/saml/idp-initiated?acs=https://sp.example.com/acs");
    let broken = send_edited(&server, login.location(), USER, |draft| {
        draft.insert("xml", "<samlp:Response>");
    });
    assert_eq!(broken.status, 400);
    assert!(broken.text().contains("is not closed"));
    let sent = send_edited(
        &server,
        login.location(),
        r#"{"error":{"code":"RequestDenied","message":""}}"#,
        |draft| {
            draft.insert("signResponse", false);
        },
    );
    let response = String::from_utf8(
        base64::decode(get(&sent.json(), &["post", "fields", "SAMLResponse"])).unwrap(),
    )
    .unwrap();
    assert!(response.contains("status:RequestDenied"));
    assert!(!response.contains("Signature"), "{response}");
}
