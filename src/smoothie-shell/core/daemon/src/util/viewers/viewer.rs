use serde_json::{Value, json};

use super::pipewire_readers::{self, Reader, Source};
use crate::util::browser_sites::Browser;
use crate::util::desktop;
use crate::util::requester::Requester;

const UNKNOWN_KEY: &str = "unknown";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site {
    pub name: String,
    pub tabs: Vec<String>,
    pub icon: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Viewer {
    pub key: String,
    pub name: Option<String>,
    pub icon: Option<String>,
    pub site: Option<Site>,
    pub browser: Option<Browser>,
}

impl Viewer {
    #[must_use]
    pub fn unknown() -> Viewer {
        Viewer {
            key: UNKNOWN_KEY.to_string(),
            name: None,
            icon: None,
            site: None,
            browser: None,
        }
    }

    #[must_use]
    pub fn named(name: String, icon: Option<String>) -> Viewer {
        if name.trim().is_empty() {
            return Viewer::unknown();
        }
        Viewer {
            key: name.to_lowercase(),
            name: Some(name),
            icon,
            site: None,
            browser: None,
        }
    }

    pub async fn of_process(pid: u32) -> Option<Viewer> {
        let requester = Requester::of(pid).await?;
        let name = requester.app.unwrap_or(requester.process);
        let viewer = Viewer::named(name, requester.icon);
        let browser = Browser::of_process(pid).await;
        Some(Viewer { browser, ..viewer })
    }

    #[must_use]
    pub fn at_site(&self, site: &Site) -> Viewer {
        Viewer {
            key: format!("{}/{}", self.key, site.name),
            site: Some(site.clone()),
            ..self.clone()
        }
    }

    #[must_use]
    pub fn to_json(&self) -> Value {
        json!({
            "key": self.key, "name": self.name, "icon": self.icon,
            "site": self.site.as_ref().map(|site| &site.name),
            "browser": self.browser.as_ref().map(|browser| browser.pid),
            "tabs": self.site.as_ref().map_or(&[][..], |site| &site.tabs[..]),
            "site_icon": self.site.as_ref().and_then(|site| site.icon.as_ref()),
        })
    }

    pub async fn all_reading(source: &Source) -> Vec<Viewer> {
        let mut viewers = Vec::new();
        for reader in pipewire_readers::reading_from(source).await {
            viewers.push(match reader {
                Reader::Process(pid) => Viewer::of_process(pid)
                    .await
                    .unwrap_or_else(Viewer::unknown),
                Reader::Sandboxed(app_id) => Viewer::sandboxed(&app_id),
            });
        }
        viewers
    }

    fn sandboxed(app_id: &str) -> Viewer {
        match desktop::installed_apps().app_for(app_id) {
            Some(app) => Viewer::named(app.name, app.icon),
            None => Viewer::named(app_id.to_string(), None),
        }
    }
}
