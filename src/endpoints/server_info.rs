//! `GET /api/info`: everything the setup page shows, the seeded users, and
//! the saved users (`null` when they live in the browser).

use crate::http::{Request, Response};
use crate::json::Value;
use crate::keys::fingerprint;
use crate::{VERSION, context, object, oidc, saml};
use rsa::sha2::{Digest, Sha256};
use sha1::Sha1;

pub fn handle(_request: &Request) -> Response {
    let context = context::get();
    let keys = &context.keys;
    let oidc = object! {
        "issuer" => context.issuer(),
        "discovery" => context.url("/.well-known/openid-configuration"),
        "authorization" => context.url("/oidc/authorize"),
        "initiateLogin" => context.url("/oidc/initiate-login"),
        "token" => context.url("/oidc/token"),
        "userinfo" => context.url("/oidc/userinfo"),
        "jwks" => context.url("/oidc/jwks"),
        "endSession" => context.url("/oidc/logout"),
        "introspection" => context.url("/oidc/introspect"),
        "revocation" => context.url("/oidc/revoke"),
        "scopes" => oidc::scopes_json(),
        "responseTypes" => Value::from(oidc::RESPONSE_TYPES.to_vec()),
        "publicKey" => keys.public_key_pem(),
        "kid" => &keys.kid,
    };
    let saml = object! {
        "entityId" => context.saml_entity_id(),
        "metadata" => context.url("/saml/metadata"),
        "sso" => context.url("/saml/sso"),
        "idpInitiated" => context.url("/saml/idp-initiated"),
        "certificate" => keys.certificate_pem(),
        "sha256" => fingerprint(&Sha256::digest(&keys.certificate)),
        "sha1" => fingerprint(&Sha1::digest(&keys.certificate)),
        "nameIdFormats" => Value::from(saml::NAME_ID_FORMATS.to_vec()),
    };
    let seed_users: Vec<Value> = context
        .seed_users
        .iter()
        .map(|user| user.to_json())
        .collect();
    Response::json(
        200,
        object! {
            "version" => VERSION,
            "baseUrl" => &context.base_url,
            "port" => u32::from(context.port),
            "tunnel" => context.tunnel,
            "ssl" => match &context.ssl_ca {
                Some(pem) => Value::Object(object! {
                    "certificate" => context.url("/ssl/ca.pem"),
                    "pem" => pem,
                }),
                None => Value::Null,
            },
            "oidc" => Value::Object(oidc),
            "saml" => Value::Object(saml),
            "seedUsers" => Value::Array(seed_users),
            "savedUsers" => context
                .saved_users
                .as_ref()
                .map_or(Value::Null, super::users::info),
        },
    )
    .header("Cache-Control", "no-store")
}
