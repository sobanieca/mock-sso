//! `GET /api/logins/<id>`: the sign-in the login page shows.

use super::json_error;
use crate::http::Response;
use crate::json::Value;
use crate::object;
use crate::store::{LOGINS, LoginRequest};

pub fn handle(id: &str) -> Response {
    let Some(login) = LOGINS.get(id) else {
        return json_error(
            404,
            "This sign-in has expired or was already used. Start it again from your app.",
        );
    };
    let body = match login {
        LoginRequest::Oidc(oidc) => object! {
            "id" => id,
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
            "id" => id,
            "protocol" => "saml",
            "app" => saml.label(),
            "details" => Value::Object(object! {
                "audience" => &saml.audience,
                "acsUrl" => &saml.acs_url,
                "nameIdFormat" => &saml.name_id_format,
                "idpInitiated" => saml.request_id.is_none(),
            }),
        },
        LoginRequest::Finished(delivery) => {
            LOGINS.remove(id);
            let mut body = object! { "id" => id, "protocol" => "finished" };
            body.insert("delivery", delivery.to_json());
            body
        }
    };
    Response::json(200, body).header("Cache-Control", "no-store")
}
