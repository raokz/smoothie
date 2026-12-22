use std::time::Duration;

use serde_json::{Value, json};
use tokio::time::Instant;
use zbus::Connection;

use crate::util::activatable_app;
use crate::util::browser_sites::{self, Browser};
use crate::util::method_calls::{self, MethodCalls};
use crate::util::requester::Requester;

const SCREEN_CAST: &str = "org.freedesktop.portal.ScreenCast";
const SELECT_SOURCES: &str = "SelectSources";
pub(super) const FRESH_FOR: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Asked {
    pub pid: u32,
    pub at: Instant,
}

impl Asked {
    #[must_use]
    pub(super) fn names_a_pick_begun(&self, began: Instant) -> bool {
        self.at + FRESH_FOR >= began && self.at <= began + FRESH_FOR
    }
}

pub(super) struct AskingApps {
    calls: MethodCalls,
    bus: &'static Connection,
}

impl AskingApps {
    pub(super) async fn watch() -> zbus::Result<AskingApps> {
        let calls = MethodCalls::watch(&[(SCREEN_CAST, SELECT_SOURCES)]).await?;
        let bus = activatable_app::session().await?;
        Ok(AskingApps { calls, bus })
    }

    pub(super) async fn next(&mut self) -> Option<Asked> {
        loop {
            let message = self.calls.next().await?;
            let header = message.header();
            let Some(sender) = header.sender() else {
                continue;
            };
            let at = Instant::now();
            if let Some(pid) = method_calls::sender_pid(self.bus, sender.as_str()).await {
                return Some(Asked { pid, at });
            }
        }
    }
}

pub(super) async fn asker(pid: u32) -> Option<Value> {
    let requester = Requester::of(pid).await?;
    let mut asker = requester.to_json();
    if requester.app.is_some() {
        asker["site"] = json!(asking_site(pid).await);
    }
    Some(asker)
}

async fn asking_site(pid: u32) -> Option<String> {
    let browser = Browser::of_process(pid).await?;
    let said: Value = browser_sites::ask_browser(&browser, "screen-asked").await?;
    said.get("site")?.as_str().map(String::from)
}
