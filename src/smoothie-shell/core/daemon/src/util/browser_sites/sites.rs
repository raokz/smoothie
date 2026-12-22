use std::collections::HashMap;
use std::future;
use std::io;
use std::time::Duration;

use tokio::io::AsyncBufReadExt;
use tokio::io::AsyncReadExt;
use tokio::io::AsyncWriteExt;
use tokio::io::BufReader;
use tokio::net::UnixStream;
use tokio::sync::mpsc;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::mpsc::UnboundedSender;
use tokio::task::JoinSet;
use tokio::time::Instant;

use super::browser::Browser;
use super::page::{Device, Page, Sharing};
use crate::util::viewers::{Site, Use, Viewer, add_use};
use crate::util::{send_if_listening, sleep_until};

const ASK: &[u8] = b"sharing\n";
const LONGEST_LINE_BYTES: u64 = 1024 * 1024;
const ASK_AGAIN_AFTER: Duration = Duration::from_secs(5);
const LONGEST_WAIT_DOUBLINGS: u32 = 4;

struct Said {
    browser: Browser,
    opened: u64,
    pages: Vec<Page>,
    ended: bool,
}

struct Watch {
    opened: u64,
    pages: Vec<Page>,
    last_named: Vec<Site>,
    hang_ups: u32,
    asks_again_at: Option<Instant>,
    _listening: JoinSet<()>,
}

impl Watch {
    fn hung_up(&mut self) {
        let doublings = self.hang_ups.min(LONGEST_WAIT_DOUBLINGS);
        self.hang_ups += 1;
        self.asks_again_at = Some(Instant::now() + ASK_AGAIN_AFTER * 2u32.pow(doublings));
    }

    fn viewers_for(&mut self, viewer: &Viewer, device: Device) -> Vec<Viewer> {
        let using: Vec<&Page> = self.pages.iter().filter(|page| page.uses(device)).collect();
        let mut sites = sites_of(&using);
        if using.is_empty() {
            sites.clone_from(&self.last_named);
        } else {
            self.last_named.clone_from(&sites);
        }
        let unnamed_page = using.iter().any(|page| page.site.is_none());
        let mut viewers: Vec<Viewer> = sites.iter().map(|site| viewer.at_site(site)).collect();
        if viewers.is_empty() || unnamed_page {
            viewers.push(viewer.clone());
        }
        viewers
    }
}

fn sites_of(pages: &[&Page]) -> Vec<Site> {
    let mut sites: Vec<Site> = Vec::new();
    for page in pages {
        let Some(name) = &page.site else {
            continue;
        };
        let tabs: Vec<String> = page.tab.iter().cloned().collect();
        match sites.iter_mut().find(|site| site.name == *name) {
            Some(site) => {
                if site.icon.is_none() {
                    site.icon.clone_from(&page.icon);
                }
                for tab in tabs {
                    if !site.tabs.contains(&tab) {
                        site.tabs.push(tab);
                    }
                }
            }
            None => sites.push(Site {
                name: name.clone(),
                tabs,
                icon: page.icon.clone(),
            }),
        }
    }
    sites
}

pub struct BrowserSites {
    device: Device,
    watches: HashMap<Browser, Watch>,
    opened: u64,
    say: UnboundedSender<Said>,
    said: UnboundedReceiver<Said>,
}

impl BrowserSites {
    #[must_use]
    pub fn new(device: Device) -> BrowserSites {
        let (say, said) = mpsc::unbounded_channel();
        BrowserSites {
            device,
            watches: HashMap::new(),
            opened: 0,
            say,
            said,
        }
    }

    pub fn follow<'viewer>(&mut self, viewers: impl Iterator<Item = &'viewer Viewer>) {
        let browsers: Vec<&Browser> = viewers
            .filter_map(|viewer| viewer.browser.as_ref())
            .collect();
        self.watches
            .retain(|browser, _| browsers.contains(&browser));
        for browser in browsers {
            if !self.watches.contains_key(browser) {
                self.watch(browser.clone());
            }
        }
    }

    fn watch(&mut self, browser: Browser) {
        self.opened += 1;
        let opened = self.opened;
        let mut listening = JoinSet::new();
        listening.spawn(listen(browser.clone(), opened, self.say.clone()));
        let (last_named, hang_ups) = self
            .watches
            .remove(&browser)
            .map(|watch| (watch.last_named, watch.hang_ups))
            .unwrap_or_default();
        self.watches.insert(
            browser,
            Watch {
                opened,
                pages: Vec::new(),
                last_named,
                hang_ups,
                asks_again_at: None,
                _listening: listening,
            },
        );
    }

    pub async fn changed(&mut self) {
        loop {
            if self.watches.is_empty() {
                return future::pending().await;
            }
            let asks_again_at = self
                .watches
                .values()
                .filter_map(|watch| watch.asks_again_at)
                .min();
            tokio::select! {
                said = self.said.recv() => {
                    let Some(said) = said else {
                        return future::pending().await;
                    };
                    if self.take(said) {
                        return;
                    }
                }
                () = sleep_until(asks_again_at) => self.ask_again(),
            }
        }
    }

    fn take(&mut self, said: Said) -> bool {
        let Some(watch) = self.watches.get_mut(&said.browser) else {
            return false;
        };
        if watch.opened != said.opened {
            return false;
        }
        if said.ended {
            watch.hung_up();
        } else {
            watch.hang_ups = 0;
        }
        if !said.ended && watch.pages == said.pages {
            return false;
        }
        watch.pages = said.pages;
        true
    }

    fn ask_again(&mut self) {
        let now = Instant::now();
        let due: Vec<Browser> = self
            .watches
            .iter()
            .filter(|(_, watch)| watch.asks_again_at.is_some_and(|at| at <= now))
            .map(|(browser, _)| browser.clone())
            .collect();
        for browser in due {
            self.watch(browser);
        }
    }

    #[must_use]
    pub fn named(&mut self, uses: &[Use]) -> Vec<Use> {
        let mut named: Vec<Use> = Vec::new();
        for using in uses {
            let watch = using
                .viewer
                .browser
                .as_ref()
                .and_then(|browser| self.watches.get_mut(browser));
            let viewers = match watch {
                Some(watch) => watch.viewers_for(&using.viewer, self.device),
                None => vec![using.viewer.clone()],
            };
            for viewer in viewers {
                add_use(&mut named, viewer, &using.on);
            }
        }
        named
    }

    #[must_use]
    pub fn named_viewers(&mut self, viewers: &[Viewer]) -> Vec<Viewer> {
        let uses: Vec<Use> = viewers
            .iter()
            .map(|viewer| Use {
                viewer: viewer.clone(),
                on: Vec::new(),
            })
            .collect();
        self.named(&uses)
            .into_iter()
            .map(|using| using.viewer)
            .collect()
    }
}

#[cfg(test)]
impl BrowserSites {
    pub(super) fn connections_opened(&self) -> u64 {
        self.opened
    }

    pub(super) fn ask_again_now(&mut self) {
        for watch in self.watches.values_mut() {
            if let Some(at) = watch.asks_again_at.as_mut() {
                *at = Instant::now();
            }
        }
    }
}

async fn listen(browser: Browser, opened: u64, say: UnboundedSender<Said>) {
    let ended = Said {
        browser: browser.clone(),
        opened,
        pages: Vec::new(),
        ended: true,
    };
    if let Err(error) = lines_of(&browser, opened, &say).await {
        log::info!("browser {}: sharing: {error}", browser.pid);
    }
    send_if_listening(&say, ended);
}

async fn lines_of(browser: &Browser, opened: u64, say: &UnboundedSender<Said>) -> io::Result<()> {
    let mut stream = UnixStream::connect(&browser.socket).await?;
    if stream.peer_cred()?.pid() != i32::try_from(browser.pid).ok() {
        return Err(io::Error::other("the socket isn't the browser's own"));
    }
    stream.write_all(ASK).await?;
    let mut reader = BufReader::new(stream);
    let mut line = Vec::new();
    loop {
        line.clear();
        (&mut reader)
            .take(LONGEST_LINE_BYTES)
            .read_until(b'\n', &mut line)
            .await?;
        if line.is_empty() {
            return Ok(());
        }
        let Ok(sharing) = serde_json::from_slice::<Sharing>(&line) else {
            return Err(io::Error::other("an answer that isn't a sharing list"));
        };
        let said = Said {
            browser: browser.clone(),
            opened,
            pages: sharing.sharing,
            ended: false,
        };
        if say.send(said).is_err() {
            return Ok(());
        }
    }
}
