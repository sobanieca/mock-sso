//! SAML 2.0 identity provider: the `AuthnRequest` of a service provider, the
//! signed `Response`, and the metadata.
//!
//! mock-sso writes every element in the form Exclusive XML Canonicalization
//! gives it (sorted attributes, namespaces declared where they are first
//! used, no self-closing tags, no whitespace between elements). So the digest
//! and the signature are computed over the text exactly as it is sent.

use crate::delivery::Delivery;
use crate::http::Request;
use crate::json::Object;
use crate::users::User;
use crate::xml::{Child, Node};
use crate::{base64, context, random, time, xml};
use rsa::sha2::{Digest, Sha256};
use std::io::Read;

const PROTOCOL: &str = "urn:oasis:names:tc:SAML:2.0:protocol";
const ASSERTION: &str = "urn:oasis:names:tc:SAML:2.0:assertion";
const DSIG: &str = "http://www.w3.org/2000/09/xmldsig#";
const EXC_C14N: &str = "http://www.w3.org/2001/10/xml-exc-c14n#";
const ENVELOPED: &str = "http://www.w3.org/2000/09/xmldsig#enveloped-signature";
const RSA_SHA256: &str = "http://www.w3.org/2001/04/xmldsig-more#rsa-sha256";
const SHA256: &str = "http://www.w3.org/2001/04/xmlenc#sha256";
const BEARER: &str = "urn:oasis:names:tc:SAML:2.0:cm:bearer";
const PASSWORD_TRANSPORT: &str =
    "urn:oasis:names:tc:SAML:2.0:ac:classes:PasswordProtectedTransport";
const BASIC_NAME_FORMAT: &str = "urn:oasis:names:tc:SAML:2.0:attrname-format:basic";
const POST_BINDING: &str = "urn:oasis:names:tc:SAML:2.0:bindings:HTTP-POST";
const REDIRECT_BINDING: &str = "urn:oasis:names:tc:SAML:2.0:bindings:HTTP-Redirect";
const SUCCESS: &str = "urn:oasis:names:tc:SAML:2.0:status:Success";
const STATUS_PREFIX: &str = "urn:oasis:names:tc:SAML:2.0:status:";
const TOP_LEVEL_STATUSES: &[&str] = &["Success", "Requester", "Responder", "VersionMismatch"];
/// Second-level statuses that blame the request: they go under `Requester`,
/// every other one under `Responder`.
const REQUESTER_STATUSES: &[&str] = &[
    "InvalidAttrNameOrValue",
    "InvalidNameIDPolicy",
    "RequestUnsupported",
    "RequestVersionDeprecated",
    "RequestVersionTooHigh",
    "RequestVersionTooLow",
    "ResourceNotRecognized",
    "TooManyResponses",
    "UnknownAttrProfile",
    "UnsupportedBinding",
];

pub const EMAIL_FORMAT: &str = "urn:oasis:names:tc:SAML:1.1:nameid-format:emailAddress";
pub const PERSISTENT_FORMAT: &str = "urn:oasis:names:tc:SAML:2.0:nameid-format:persistent";
pub const TRANSIENT_FORMAT: &str = "urn:oasis:names:tc:SAML:2.0:nameid-format:transient";
pub const UNSPECIFIED_FORMAT: &str = "urn:oasis:names:tc:SAML:1.1:nameid-format:unspecified";
pub const NAME_ID_FORMATS: &[&str] = &[
    EMAIL_FORMAT,
    PERSISTENT_FORMAT,
    TRANSIENT_FORMAT,
    UNSPECIFIED_FORMAT,
];

const ASSERTION_TTL: u64 = 5 * 60;
const SESSION_TTL: u64 = 8 * 60 * 60;

#[derive(Clone, Debug, PartialEq)]
pub struct SamlRequest {
    /// The `ID` of the `AuthnRequest`; none for an IdP-initiated sign-in.
    pub request_id: Option<String>,
    pub acs_url: String,
    /// The entity ID of the service provider: the audience of the assertion.
    pub audience: String,
    pub relay_state: Option<String>,
    pub name_id_format: String,
}

/// Decodes `SAMLRequest`: deflated for the Redirect binding, plain for POST.
fn decode_message(encoded: &str, deflated: bool) -> Result<String, String> {
    let bytes = base64::decode(encoded).map_err(|_| "SAMLRequest is not valid base64")?;
    if deflated {
        let mut text = String::new();
        if flate2::read::DeflateDecoder::new(bytes.as_slice())
            .read_to_string(&mut text)
            .is_ok()
        {
            return Ok(text);
        }
    }
    String::from_utf8(bytes).map_err(|_| "SAMLRequest is not deflated XML".to_string())
}

impl SamlRequest {
    /// Reads the request of `/saml/sso`, from the query (Redirect binding)
    /// or the form (POST binding). `acs` in the query replaces the address
    /// the request gives, for service providers that leave it out.
    pub fn parse(request: &Request) -> Result<SamlRequest, String> {
        let deflated = request.method == "GET";
        let encoded = request
            .param_value("SAMLRequest")
            .ok_or("The request has no SAMLRequest")?;
        let message = decode_message(&encoded, deflated)?;
        let elements = xml::elements(&message);
        let authn =
            xml::find(&elements, "AuthnRequest").ok_or("SAMLRequest holds no AuthnRequest")?;
        let audience = xml::find(&elements, "Issuer")
            .map(|issuer| issuer.text.clone())
            .filter(|issuer| !issuer.is_empty())
            .ok_or("The AuthnRequest has no Issuer")?;
        let acs_url = request
            .query_value("acs")
            .or_else(|| {
                authn
                    .attribute("AssertionConsumerServiceURL")
                    .map(str::to_string)
            })
            .ok_or(
                "The AuthnRequest has no AssertionConsumerServiceURL. Add ?acs=<url> to the SSO URL in the service provider",
            )?;
        let name_id_format = xml::find(&elements, "NameIDPolicy")
            .and_then(|policy| policy.attribute("Format"))
            .filter(|format| NAME_ID_FORMATS.contains(format))
            .unwrap_or(EMAIL_FORMAT)
            .to_string();
        Ok(SamlRequest {
            request_id: authn.attribute("ID").map(str::to_string),
            acs_url,
            audience,
            relay_state: request.param_value("RelayState"),
            name_id_format,
        })
    }

    /// A sign-in the identity provider starts, with no `AuthnRequest`.
    pub fn idp_initiated(request: &Request) -> Result<SamlRequest, String> {
        let acs_url = request
            .query_value("acs")
            .ok_or("Pass the address of the service provider as ?acs=<url>")?;
        Ok(SamlRequest {
            request_id: None,
            audience: request
                .query_value("audience")
                .unwrap_or_else(|| acs_url.clone()),
            acs_url,
            relay_state: request
                .query_value("relay_state")
                .or_else(|| request.query_value("RelayState")),
            name_id_format: request
                .query_value("name_id_format")
                .filter(|format| NAME_ID_FORMATS.contains(&format.as_str()))
                .unwrap_or_else(|| EMAIL_FORMAT.to_string()),
        })
    }

    pub fn label(&self) -> String {
        self.audience.clone()
    }

    fn deliver(&self, response: &str) -> Delivery {
        let mut fields = vec![(
            "SAMLResponse".to_string(),
            base64::encode(response.as_bytes()),
        )];
        if let Some(relay_state) = &self.relay_state {
            fields.push(("RelayState".to_string(), relay_state.clone()));
        }
        Delivery::Post {
            action: self.acs_url.clone(),
            fields,
        }
    }

    /// The response for the person to edit before it is sent: unsigned and
    /// indented, with the address it is posted to and the `RelayState`.
    pub fn draft(&self, outcome: &Outcome) -> Object {
        let now = time::now();
        let assertion = match outcome {
            Outcome::SignedIn(user) => unsigned_assertion(self, user, now).0,
            Outcome::Failed { .. } => String::new(),
        };
        let (response, _) = unsigned_response(self, outcome, &assertion, now);
        let xml = xml::parse(&response)
            .expect("mock-sso writes well-formed XML")
            .pretty();
        crate::object! {
            "protocol" => "saml",
            "action" => &self.acs_url,
            "relayState" => self.relay_state.clone(),
            "xml" => xml,
            "signAssertion" => true,
            "signResponse" => true,
        }
    }

    pub fn complete(&self, user: &User) -> Delivery {
        self.deliver(&signed_response(
            self,
            &Outcome::SignedIn(user),
            time::now(),
        ))
    }

    pub fn cancel(&self) -> Delivery {
        self.simulate_error("AuthnFailed", "The sign-in was cancelled on the login page")
    }

    /// A response with the status the person chose on the login page: a
    /// status name such as `AuthnFailed`, or a full status URN.
    pub fn simulate_error(&self, code: &str, message: &str) -> Delivery {
        self.deliver(&signed_response(
            self,
            &Outcome::failed(code, message),
            time::now(),
        ))
    }
}

/// Sends a response the person edited: `{ action, relayState, xml,
/// signAssertion, signResponse }`. The XML is written in its canonical form
/// and signed as asked, so a signature verifies whatever the edit.
pub fn send_edited(edit: &Object) -> Result<Delivery, String> {
    let action = edit
        .get_str("action")
        .map(str::trim)
        .filter(|action| !action.is_empty())
        .ok_or("The response needs the address it is posted to (action)")?;
    let text = edit
        .get_str("xml")
        .ok_or("The response needs its XML (xml)")?;
    let mut root = xml::parse(text)?;
    root.strip_indentation();
    let scope = root.declarations();
    if let Some(assertion) = root
        .child_mut("Assertion")
        .filter(|_| edit.is_true("signAssertion"))
    {
        sign_node(assertion, &scope)?;
    }
    if edit.is_true("signResponse") {
        sign_node(&mut root, &[])?;
    }
    let mut fields = vec![(
        "SAMLResponse".to_string(),
        base64::encode(root.canonical(&[]).as_bytes()),
    )];
    if let Some(relay_state) = edit.get_str("relayState").filter(|value| !value.is_empty()) {
        fields.push(("RelayState".to_string(), relay_state.to_string()));
    }
    Ok(Delivery::Post {
        action: action.to_string(),
        fields,
    })
}

/// Signs an element of an edited document in place, replacing a signature it
/// had. `inherited` are the namespaces its ancestors declare.
fn sign_node(node: &mut Node, inherited: &[(String, String)]) -> Result<(), String> {
    let id = node
        .attribute("ID")
        .filter(|id| !id.is_empty())
        .ok_or_else(|| format!("<{}> needs an ID attribute to be signed", node.name))?
        .to_string();
    node.children.retain(
        |child| !matches!(child, Child::Element(element) if element.local_name() == "Signature"),
    );
    let signature = xml::parse(&signature(&node.canonical(inherited), &id))
        .expect("mock-sso writes well-formed XML");
    let at = node.position("Issuer").map_or(0, |index| index + 1);
    node.children.insert(at, Child::Element(signature));
    Ok(())
}

fn digest(text: &str) -> String {
    base64::encode(&Sha256::digest(text.as_bytes()))
}

/// The enveloped signature of a canonical element whose `ID` is `id`.
fn signature(element: &str, id: &str) -> String {
    let keys = &context::get().keys;
    let id = xml::attribute(id);
    let signed_info_content = format!(
        r##"<ds:CanonicalizationMethod Algorithm="{EXC_C14N}"></ds:CanonicalizationMethod><ds:SignatureMethod Algorithm="{RSA_SHA256}"></ds:SignatureMethod><ds:Reference URI="#{id}"><ds:Transforms><ds:Transform Algorithm="{ENVELOPED}"></ds:Transform><ds:Transform Algorithm="{EXC_C14N}"></ds:Transform></ds:Transforms><ds:DigestMethod Algorithm="{SHA256}"></ds:DigestMethod><ds:DigestValue>{}</ds:DigestValue></ds:Reference>"##,
        digest(element)
    );
    let canonical_signed_info =
        format!(r#"<ds:SignedInfo xmlns:ds="{DSIG}">{signed_info_content}</ds:SignedInfo>"#);
    let signature_value = base64::encode(&keys.sign(canonical_signed_info.as_bytes()));
    format!(
        r#"<ds:Signature xmlns:ds="{DSIG}"><ds:SignedInfo>{signed_info_content}</ds:SignedInfo><ds:SignatureValue>{signature_value}</ds:SignatureValue><ds:KeyInfo><ds:X509Data><ds:X509Certificate>{}</ds:X509Certificate></ds:X509Data></ds:KeyInfo></ds:Signature>"#,
        keys.certificate_base64()
    )
}

/// Signs a canonical element with an enveloped signature, placed right after
/// its `Issuer`.
fn sign(element: &str, id: &str) -> String {
    let signature = signature(element, id);
    let issuer_end = element
        .find("</saml:Issuer>")
        .map(|index| index + "</saml:Issuer>".len())
        .expect("a signed element has an Issuer");
    format!(
        "{}{signature}{}",
        &element[..issuer_end],
        &element[issuer_end..]
    )
}

fn issuer() -> String {
    format!(
        r#"<saml:Issuer xmlns:saml="{ASSERTION}">{}</saml:Issuer>"#,
        xml::text(&context::get().saml_entity_id())
    )
}

fn name_id(request: &SamlRequest, user: &User) -> String {
    match request.name_id_format.as_str() {
        PERSISTENT_FORMAT => user.sub.clone(),
        TRANSIENT_FORMAT => random::saml_id(),
        _ => user.email.clone(),
    }
}

/// The assertion before it is signed, and its `ID`.
fn unsigned_assertion(request: &SamlRequest, user: &User, now: u64) -> (String, String) {
    let id = random::saml_id();
    let entity_id = xml::text(&context::get().saml_entity_id());
    let in_response_to = request
        .request_id
        .as_ref()
        .map(|id| format!(r#" InResponseTo="{}""#, xml::attribute(id)))
        .unwrap_or_default();
    let attributes: String = user
        .saml_attributes()
        .iter()
        .map(|(name, values)| {
            let values: String = values
                .iter()
                .map(|value| format!("<saml:AttributeValue>{}</saml:AttributeValue>", xml::text(value)))
                .collect();
            format!(
                r#"<saml:Attribute Name="{}" NameFormat="{BASIC_NAME_FORMAT}">{values}</saml:Attribute>"#,
                xml::attribute(name)
            )
        })
        .collect();
    let unsigned = format!(
        concat!(
            r#"<saml:Assertion xmlns:saml="{assertion_ns}" ID="{id}" IssueInstant="{now}" Version="2.0">"#,
            r#"<saml:Issuer>{entity_id}</saml:Issuer>"#,
            r#"<saml:Subject><saml:NameID Format="{format}">{name_id}</saml:NameID>"#,
            r#"<saml:SubjectConfirmation Method="{bearer}"><saml:SubjectConfirmationData{in_response_to} NotOnOrAfter="{expires}" Recipient="{acs}"></saml:SubjectConfirmationData></saml:SubjectConfirmation></saml:Subject>"#,
            r#"<saml:Conditions NotBefore="{not_before}" NotOnOrAfter="{expires}"><saml:AudienceRestriction><saml:Audience>{audience}</saml:Audience></saml:AudienceRestriction></saml:Conditions>"#,
            r#"<saml:AuthnStatement AuthnInstant="{now}" SessionIndex="{session}" SessionNotOnOrAfter="{session_end}"><saml:AuthnContext><saml:AuthnContextClassRef>{password}</saml:AuthnContextClassRef></saml:AuthnContext></saml:AuthnStatement>"#,
            r#"<saml:AttributeStatement>{attributes}</saml:AttributeStatement>"#,
            r#"</saml:Assertion>"#,
        ),
        assertion_ns = ASSERTION,
        id = id,
        now = time::iso(now),
        entity_id = entity_id,
        format = request.name_id_format,
        name_id = xml::text(&name_id(request, user)),
        bearer = BEARER,
        in_response_to = in_response_to,
        expires = time::iso(now + ASSERTION_TTL),
        acs = xml::attribute(&request.acs_url),
        not_before = time::iso(now.saturating_sub(60)),
        audience = xml::text(&request.audience),
        session = random::saml_id(),
        session_end = time::iso(now + SESSION_TTL),
        password = PASSWORD_TRANSPORT,
        attributes = attributes,
    );
    (unsigned, id)
}

fn assertion(request: &SamlRequest, user: &User, now: u64) -> String {
    let (unsigned, id) = unsigned_assertion(request, user, now);
    sign(&unsigned, &id)
}

pub enum Outcome<'a> {
    SignedIn(&'a User),
    /// The top-level status URN, the second-level one if any, and the
    /// `StatusMessage`.
    Failed {
        status: (String, Option<String>),
        message: &'a str,
    },
}

impl<'a> Outcome<'a> {
    pub fn failed(code: &str, message: &'a str) -> Outcome<'a> {
        Outcome::Failed {
            status: status_codes(code),
            message,
        }
    }
}

fn status_urn(code: &str) -> String {
    if code.starts_with("urn:") {
        code.to_string()
    } else {
        format!("{STATUS_PREFIX}{code}")
    }
}

/// The top-level and second-level status of a status name or URN.
pub fn status_codes(code: &str) -> (String, Option<String>) {
    let name = code.trim().rsplit(':').next().unwrap_or_default();
    if TOP_LEVEL_STATUSES.contains(&name) {
        return (status_urn(code.trim()), None);
    }
    let top = if REQUESTER_STATUSES.contains(&name) {
        "Requester"
    } else {
        "Responder"
    };
    (status_urn(top), Some(status_urn(code.trim())))
}

fn status(outcome: &Outcome) -> String {
    match outcome {
        Outcome::SignedIn(_) => format!(
            r#"<samlp:Status><samlp:StatusCode Value="{SUCCESS}"></samlp:StatusCode></samlp:Status>"#
        ),
        Outcome::Failed {
            status: (top, second),
            message,
        } => {
            let second = second
                .as_ref()
                .map(|code| {
                    format!(
                        r#"<samlp:StatusCode Value="{}"></samlp:StatusCode>"#,
                        xml::attribute(code)
                    )
                })
                .unwrap_or_default();
            let message = if message.is_empty() {
                String::new()
            } else {
                format!(
                    "<samlp:StatusMessage>{}</samlp:StatusMessage>",
                    xml::text(message)
                )
            };
            format!(
                r#"<samlp:Status><samlp:StatusCode Value="{}">{second}</samlp:StatusCode>{message}</samlp:Status>"#,
                xml::attribute(top)
            )
        }
    }
}

/// The `Response` before it is signed, around `assertion`, and its `ID`.
fn unsigned_response(
    request: &SamlRequest,
    outcome: &Outcome,
    assertion: &str,
    now: u64,
) -> (String, String) {
    let id = random::saml_id();
    let in_response_to = request
        .request_id
        .as_ref()
        .map(|id| format!(r#" InResponseTo="{}""#, xml::attribute(id)))
        .unwrap_or_default();
    let unsigned = format!(
        r#"<samlp:Response xmlns:samlp="{PROTOCOL}" Destination="{}" ID="{id}"{in_response_to} IssueInstant="{}" Version="2.0">{}{}{assertion}</samlp:Response>"#,
        xml::attribute(&request.acs_url),
        time::iso(now),
        issuer(),
        status(outcome),
    );
    (unsigned, id)
}

/// A `Response` signed as a whole: with a signed assertion for a user, or
/// with an error status and no assertion.
pub fn signed_response(request: &SamlRequest, outcome: &Outcome, now: u64) -> String {
    let assertion = match outcome {
        Outcome::SignedIn(user) => assertion(request, user, now),
        Outcome::Failed { .. } => String::new(),
    };
    let (unsigned, id) = unsigned_response(request, outcome, &assertion, now);
    sign(&unsigned, &id)
}

/// The `EntityDescriptor` of the identity provider.
pub fn metadata() -> String {
    let context = context::get();
    let entity_id = xml::attribute(&context.saml_entity_id());
    let sso = xml::attribute(&context.url("/saml/sso"));
    let formats: String = NAME_ID_FORMATS
        .iter()
        .map(|format| format!("<md:NameIDFormat>{format}</md:NameIDFormat>"))
        .collect();
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8"?>"#,
            "\n",
            r#"<md:EntityDescriptor xmlns:md="urn:oasis:names:tc:SAML:2.0:metadata" entityID="{entity_id}">"#,
            r#"<md:IDPSSODescriptor WantAuthnRequestsSigned="false" protocolSupportEnumeration="{protocol}">"#,
            r#"<md:KeyDescriptor use="signing"><ds:KeyInfo xmlns:ds="{dsig}"><ds:X509Data><ds:X509Certificate>{certificate}</ds:X509Certificate></ds:X509Data></ds:KeyInfo></md:KeyDescriptor>"#,
            "{formats}",
            r#"<md:SingleSignOnService Binding="{redirect}" Location="{sso}"/>"#,
            r#"<md:SingleSignOnService Binding="{post}" Location="{sso}"/>"#,
            r#"</md:IDPSSODescriptor></md:EntityDescriptor>"#,
            "\n",
        ),
        entity_id = entity_id,
        protocol = PROTOCOL,
        dsig = DSIG,
        certificate = context.keys.certificate_base64(),
        formats = formats,
        redirect = REDIRECT_BINDING,
        post = POST_BINDING,
        sso = sso,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_status_names_to_urns() {
        let urn = |name: &str| format!("{STATUS_PREFIX}{name}");
        assert_eq!(
            status_codes("AuthnFailed"),
            (urn("Responder"), Some(urn("AuthnFailed")))
        );
        assert_eq!(
            status_codes("InvalidNameIDPolicy"),
            (urn("Requester"), Some(urn("InvalidNameIDPolicy")))
        );
        assert_eq!(status_codes("Requester"), (urn("Requester"), None));
        assert_eq!(
            status_codes("urn:example:Custom"),
            (urn("Responder"), Some("urn:example:Custom".to_string()))
        );
    }
}
