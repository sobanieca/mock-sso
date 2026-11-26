//! What every endpoint reads: the public address, the signing key and the
//! seeded users. Set once at startup.

use crate::keys::Keys;
use crate::users::User;
use std::sync::OnceLock;

pub struct Context {
    /// The address apps and browsers reach mock-sso at, without a trailing
    /// slash: `http://localhost:<port>`, or the `--tunnel` URL.
    pub base_url: String,
    pub port: u16,
    pub tunnel: bool,
    pub keys: Keys,
    pub seed_users: Vec<User>,
}

static CONTEXT: OnceLock<Context> = OnceLock::new();

pub fn init(context: Context) {
    if CONTEXT.set(context).is_err() {
        panic!("the context is set once");
    }
}

pub fn get() -> &'static Context {
    CONTEXT.get().expect("the context is set at startup")
}

impl Context {
    pub fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base_url)
    }

    /// The issuer of OIDC tokens and the entity ID of the SAML identity
    /// provider.
    pub fn issuer(&self) -> &str {
        &self.base_url
    }

    pub fn saml_entity_id(&self) -> String {
        self.url("/saml/metadata")
    }
}
