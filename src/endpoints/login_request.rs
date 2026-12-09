//! `GET /api/logins/<id>`: the sign-in the login page shows.

use super::json_error;
use crate::http::Response;
use crate::json::{Object, Value};
use crate::object;
use crate::store::{LOGINS, LoginRequest};

/// The protocol, the app and the request of a sign-in that waits for an
/// answer. `None` for a sign-in that is already finished.
pub fn describe(login: &LoginRequest) -> Option<Object> {
    let body = match login {
        LoginRequest::Oidc(oidc) => object! {
            "protocol" => "oidc",
            "app" => oidc.label(),
            "loginHint" => oidc.login_hint.clone(),
            "details" => Value::Object(object! {
                "clientId" => &oidc.client_id,
                "redirectUri" => &oidc.redirect_uri,
                "scope" => &oidc.scope,
                "responseType" => oidc.response_types.join(" "),
            }),
        },
        LoginRequest::Saml(saml) => object! {
            "protocol" => "saml",
            "app" => saml.label(),
            "details" => Value::Object(object! {
                "audience" => &saml.audience,
                "acsUrl" => &saml.acs_url,
                "nameIdFormat" => &saml.name_id_format,
                "idpInitiated" => saml.request_id.is_none(),
            }),
        },
        LoginRequest::Finished(_) => return None,
    };
    Some(body)
}

pub fn handle(id: &str) -> Response {
    let Some(login) = LOGINS.get(id) else {
        return json_error(
            404,
            "This sign-in has expired or was already used. Start it again from your app.",
        );
    };
    let mut body = object! { "id" => id };
    if let LoginRequest::Finished(delivery) = &login {
        LOGINS.remove(id);
        body.insert("protocol", "finished");
        body.insert("delivery", delivery.to_json());
    }
    for (key, value) in describe(&login).iter().flat_map(Object::iter) {
        body.insert(key.clone(), value.clone());
    }
    Response::json(200, body).header("Cache-Control", "no-store")
}
