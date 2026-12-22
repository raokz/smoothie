use std::env;
use std::path::Path;
use std::path::PathBuf;

use serde::Deserialize;
use serde_json::Value;
use serde_json::json;
use tokio::sync::mpsc;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::mpsc::UnboundedSender;
use tokio::task::JoinSet;

use super::apps;
use crate::hub::Hub;
use crate::mailbox::CmdError;
use crate::module::Ctx;
use crate::modules::hypr;
use crate::options::Profile;
use crate::util::browser_sites;
use crate::util::send_if_listening;

pub(super) const FOCUS_TAB: &str = "launcher.focus_tab";
pub(super) const ZEN_FOLDER: &str = "zen";
const TEST_SOCKETS_FOLDER: &str = "SMOOTHIE_CORE_BROWSER_SOCKETS";

#[derive(Clone, Debug, Deserialize)]
pub(super) struct Tab {
    #[serde(skip)]
    pub pid: u32,
    #[serde(skip)]
    pub browser: String,
    pub id: String,
    #[serde(default)]
    pub title: Option<String>,
    pub url: String,
    #[serde(default)]
    pub space: Option<String>,
    #[serde(default)]
    pub selected: bool,
    #[serde(default)]
    pub last_used: f64,
}

#[derive(Deserialize)]
struct TabsAnswer {
    tabs: Vec<Tab>,
}

#[derive(Deserialize)]
struct FocusAnswer {
    ok: bool,
    #[serde(default)]
    title: Option<String>,
}

pub(super) struct TabsArrived {
    opening: u64,
    tabs: Vec<Tab>,
}

enum Held {
    NotAsked,
    Asking,
    Answered(Vec<Tab>),
}

pub(super) struct OpenTabs {
    folder: Option<PathBuf>,
    held: Held,
    opening: u64,
    arrived_sender: UnboundedSender<TabsArrived>,
    pub arrived: UnboundedReceiver<TabsArrived>,
}

#[must_use]
pub(super) fn tabs_folder(profile: Profile) -> Option<PathBuf> {
    let folder = match profile {
        Profile::Test => env::var_os(TEST_SOCKETS_FOLDER).map(PathBuf::from),
        Profile::Live | Profile::Dev => Some(browser_sites::sockets_folder()),
    };
    folder.filter(|folder| !folder.as_os_str().is_empty())
}

impl OpenTabs {
    #[must_use]
    pub(super) fn new(folder: Option<PathBuf>) -> OpenTabs {
        let (arrived_sender, arrived) = mpsc::unbounded_channel();
        OpenTabs {
            folder,
            held: Held::NotAsked,
            opening: 0,
            arrived_sender,
            arrived,
        }
    }

    #[must_use]
    pub(super) fn tabs(&self) -> &[Tab] {
        match &self.held {
            Held::Answered(tabs) => tabs,
            Held::NotAsked | Held::Asking => &[],
        }
    }

    #[must_use]
    pub(super) fn is_asking(&self) -> bool {
        matches!(self.held, Held::Asking)
    }

    #[must_use]
    pub(super) fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    pub(super) fn close(&mut self) {
        self.opening += 1;
        self.held = Held::NotAsked;
    }

    pub(super) fn ask_once(&mut self, ctx: &Ctx) {
        let Some(folder) = self.folder.clone() else {
            return;
        };
        if !matches!(self.held, Held::NotAsked) {
            return;
        }
        self.held = Held::Asking;
        let opening = self.opening;
        let arrived = self.arrived_sender.clone();
        ctx.spawn(async move {
            let tabs = open_tabs(folder).await;
            send_if_listening(&arrived, TabsArrived { opening, tabs });
        });
    }

    pub(super) fn take(&mut self, arrived: TabsArrived) {
        if arrived.opening == self.opening {
            self.held = Held::Answered(arrived.tabs);
        }
    }
}

async fn open_tabs(folder: PathBuf) -> Vec<Tab> {
    let mut asked = JoinSet::new();
    for (browser, pid, socket) in browser_sites::browser_sockets(&folder).await {
        asked.spawn(async move {
            let answer: Option<TabsAnswer> = browser_sites::ask(&socket, "tabs").await;
            let tabs = answer.map(|answer| answer.tabs).unwrap_or_default();
            tabs.into_iter()
                .map(|tab| Tab {
                    pid,
                    browser: browser.clone(),
                    ..tab
                })
                .collect::<Vec<Tab>>()
        });
    }
    let mut tabs = Vec::new();
    while let Some(Ok(answered)) = asked.join_next().await {
        tabs.extend(answered);
    }
    tabs
}

pub(super) async fn switch_to(hub: Hub, folder: PathBuf, args: Value) -> Result<Value, CmdError> {
    let zen = args
        .get("zen")
        .and_then(Value::as_u64)
        .and_then(|zen| u32::try_from(zen).ok())
        .ok_or_else(|| CmdError::bad_request("zen: the Zen process's pid".into()))?;
    let tab = args
        .get("tab")
        .and_then(Value::as_str)
        .ok_or_else(|| CmdError::bad_request("tab: the tab's id".into()))?;
    let socket = browser_sites::socket_of(&folder, zen).await;
    let answer: Option<FocusAnswer> = match socket {
        Some(socket) => browser_sites::ask(&socket, &format!("focus {tab}")).await,
        None => None,
    };
    let Some(FocusAnswer { ok: true, title }) = answer else {
        return Err(CmdError::new(
            "failed",
            "the browser didn't switch to the tab".into(),
        ));
    };
    let clients = hypr::socket::query("clients")
        .await
        .map_err(|error| CmdError::new("failed", format!("Hyprland: {error}")))?;
    let address = zen_window(&clients, zen, title.as_deref().unwrap_or(""))
        .ok_or_else(|| CmdError::not_found("no window of that browser shows the tab".into()))?;
    hub.ask("hypr.focus_window", json!({"address": address}))
        .await
        .unwrap_or_else(|_| Err(CmdError::new("internal", "no answer".into())))
}

fn zen_window(clients: &Value, zen: u32, title: &str) -> Option<String> {
    let windows: Vec<Value> = apps::windows_of(clients)
        .into_iter()
        .filter(|client| client.get("pid").and_then(Value::as_u64) == Some(u64::from(zen)))
        .collect();
    let window = windows
        .iter()
        .find(|client| client.get("title").and_then(Value::as_str) == Some(title))
        .or_else(|| windows.first())?;
    window
        .get("address")
        .and_then(Value::as_str)
        .map(String::from)
}
