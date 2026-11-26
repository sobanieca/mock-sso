//! In-memory records that live for a few minutes: sign-ins waiting for the
//! login page, the grants of responses being edited, authorization codes,
//! refresh tokens and playground results.
//! A restart forgets them, as a sign-in that is under way is short.

use crate::delivery::Delivery;
use crate::oidc::{Grant, OidcRequest};
use crate::saml::SamlRequest;
use crate::time;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

pub const LOGIN_TTL: u64 = 30 * 60;
pub const CODE_TTL: u64 = 5 * 60;
pub const REFRESH_TTL: u64 = 30 * 24 * 60 * 60;
pub const PLAYGROUND_TTL: u64 = 30 * 60;

#[derive(Clone, Debug)]
pub enum LoginRequest {
    Oidc(OidcRequest),
    Saml(SamlRequest),
    /// An answer that needs no user, such as an error for a `form_post`
    /// client: the login page only posts it.
    Finished(Delivery),
}

struct Entry<T> {
    value: T,
    expires_at: u64,
}

pub struct Table<T> {
    entries: Mutex<HashMap<String, Entry<T>>>,
}

impl<T: Clone> Table<T> {
    fn new() -> Self {
        Table {
            entries: Mutex::new(HashMap::new()),
        }
    }

    pub fn insert(&self, key: String, value: T, ttl: u64) {
        let now = time::now();
        let mut entries = self.entries.lock().unwrap_or_else(|err| err.into_inner());
        entries.retain(|_, entry| entry.expires_at > now);
        entries.insert(
            key,
            Entry {
                value,
                expires_at: now + ttl,
            },
        );
    }

    pub fn get(&self, key: &str) -> Option<T> {
        let entries = self.entries.lock().unwrap_or_else(|err| err.into_inner());
        entries
            .get(key)
            .filter(|entry| entry.expires_at > time::now())
            .map(|entry| entry.value.clone())
    }

    /// Takes the value out: a code works once.
    pub fn take(&self, key: &str) -> Option<T> {
        let mut entries = self.entries.lock().unwrap_or_else(|err| err.into_inner());
        entries
            .remove(key)
            .filter(|entry| entry.expires_at > time::now())
            .map(|entry| entry.value)
    }

    pub fn remove(&self, key: &str) {
        let mut entries = self.entries.lock().unwrap_or_else(|err| err.into_inner());
        entries.remove(key);
    }
}

pub static LOGINS: LazyLock<Table<LoginRequest>> = LazyLock::new(Table::new);
/// The grant of an OIDC sign-in that the person edits on the login page,
/// by the id of the sign-in.
pub static DRAFT_GRANTS: LazyLock<Table<Grant>> = LazyLock::new(Table::new);
pub static CODES: LazyLock<Table<Grant>> = LazyLock::new(Table::new);
pub static REFRESH_TOKENS: LazyLock<Table<Grant>> = LazyLock::new(Table::new);
/// The SAML responses the playground received, as XML.
pub static PLAYGROUND_RESPONSES: LazyLock<Table<String>> = LazyLock::new(Table::new);
