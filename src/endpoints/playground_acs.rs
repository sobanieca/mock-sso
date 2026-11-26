//! `POST /playground/saml`: the assertion consumer service of the
//! playground. Keeps the response and sends the browser to the playground
//! page, which shows it.

use crate::http::url::encode_component;
use crate::http::{Request, Response};
use crate::store::{self, PLAYGROUND_RESPONSES};
use crate::{base64, random};

pub fn handle(request: &Request) -> Response {
    let Some(encoded) = request.param_value("SAMLResponse") else {
        return super::error_page("The playground received no SAMLResponse");
    };
    let Ok(xml) =
        base64::decode(&encoded).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
    else {
        return super::error_page("The SAMLResponse is not valid base64");
    };
    let id = random::hex_id();
    PLAYGROUND_RESPONSES.insert(id.clone(), xml, store::PLAYGROUND_TTL);
    let relay_state = request
        .param_value("RelayState")
        .map(|state| format!("&relayState={}", encode_component(&state)))
        .unwrap_or_default();
    Response::redirect(&format!("/playground?saml={id}{relay_state}"))
}
