use std::time::Duration;

use serde_json::Value;
use tokio::time::Instant;
use zbus::zvariant::OwnedObjectPath;
use zbus::{Connection, Message};

use crate::util::method_calls::MethodCalls;

const SECRET_PROMPT: &str = "org.freedesktop.Secret.Prompt";
const SECRET_SERVICE: &str = "org.freedesktop.Secret.Service";
const PROMPT_METHOD: &str = "Prompt";
const UNLOCK_METHOD: &str = "Unlock";
const COLLECTION_PREFIX: &str = "/org/freedesktop/secrets/collection/";
const ALIAS_PREFIX: &str = "/org/freedesktop/secrets/aliases/";
const SECRETS: &str = "org.freedesktop.secrets";
const SECRETS_PATH: &str = "/org/freedesktop/secrets";
pub(super) const FRESH_FOR: Duration = Duration::from_secs(3);

pub(super) struct SecretCall {
    pub sender: String,
    pub unlocking: Option<OwnedObjectPath>,
}

#[derive(Debug, Default, PartialEq)]
pub(super) struct Learned {
    pub requester: Option<Value>,
    pub keyring: Option<String>,
}

struct Seen<T> {
    at: Instant,
    value: T,
}

impl<T: Clone> Seen<T> {
    fn now(value: &T) -> Seen<T> {
        Seen {
            at: Instant::now(),
            value: value.clone(),
        }
    }
}

#[derive(Default)]
pub(super) struct RecentCalls {
    requester: Option<Seen<Value>>,
    keyring: Option<Seen<String>>,
}

fn fresh<T: Clone>(seen: Option<&Seen<T>>, prompt_began: Instant) -> Option<T> {
    seen.filter(|seen| seen.at + FRESH_FOR >= prompt_began)
        .map(|seen| seen.value.clone())
}

impl RecentCalls {
    pub(super) fn note(&mut self, keyring: Option<String>, requester: Option<Value>) -> Learned {
        if let Some(keyring) = &keyring {
            self.keyring = Some(Seen::now(keyring));
        }
        if let Some(requester) = &requester {
            self.requester = Some(Seen::now(requester));
        }
        Learned { requester, keyring }
    }

    #[must_use]
    pub(super) fn guess_for_prompt(&self, began: Instant) -> Learned {
        Learned {
            requester: fresh(self.requester.as_ref(), began),
            keyring: fresh(self.keyring.as_ref(), began),
        }
    }
}

pub(super) struct SecretCalls {
    calls: MethodCalls,
}

impl SecretCalls {
    pub(super) async fn watch() -> zbus::Result<SecretCalls> {
        let calls = MethodCalls::watch(&[
            (SECRET_PROMPT, PROMPT_METHOD),
            (SECRET_SERVICE, UNLOCK_METHOD),
        ])
        .await?;
        Ok(SecretCalls { calls })
    }

    pub(super) async fn next(&mut self) -> Option<SecretCall> {
        loop {
            let message = self.calls.next().await?;
            if let Some(call) = secret_call(&message) {
                return Some(call);
            }
        }
    }
}

fn secret_call(message: &Message) -> Option<SecretCall> {
    let header = message.header();
    let sender = header.sender()?.to_string();
    let unlocking = match (header.interface()?.as_str(), header.member()?.as_str()) {
        (SECRET_PROMPT, PROMPT_METHOD) => None,
        (SECRET_SERVICE, UNLOCK_METHOD) => {
            let (objects,): (Vec<OwnedObjectPath>,) = message.body().deserialize().ok()?;
            objects.into_iter().next()
        }
        _ => return None,
    };
    Some(SecretCall { sender, unlocking })
}

fn first_part(rest: &str) -> String {
    rest.split('/').next().unwrap_or(rest).to_string()
}

pub(super) async fn keyring_name(bus: &Connection, unlocking: &OwnedObjectPath) -> Option<String> {
    let path = unlocking.as_str();
    if let Some(rest) = path.strip_prefix(COLLECTION_PREFIX) {
        return Some(first_part(rest));
    }
    let alias = first_part(path.strip_prefix(ALIAS_PREFIX)?);
    let service = zbus::Proxy::new(bus, SECRETS, SECRETS_PATH, SECRET_SERVICE)
        .await
        .ok()?;
    let collection: OwnedObjectPath = service.call("ReadAlias", &(alias,)).await.ok()?;
    collection
        .as_str()
        .strip_prefix(COLLECTION_PREFIX)
        .map(first_part)
}
