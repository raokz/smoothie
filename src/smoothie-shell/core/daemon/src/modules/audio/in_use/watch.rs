use std::mem;

use serde_json::{Value, json};
use tokio::task::JoinSet;
use tokio::time::Instant;

use super::super::pw::Model;
use super::lineages::Lineages;
use super::look::{self, Look};
use super::microphones;
use super::reading::{self, Reading};
use crate::util::browser_sites::{BrowserSites, Device};
use crate::util::viewers::{Moment, Use, UseBoard, Viewer};

pub(in super::super) struct InUseWatch {
    readings: Vec<Reading>,
    lineages: Lineages,
    board: UseBoard,
    uses: Vec<Use>,
    named: Vec<Use>,
    sites: BrowserSites,
    listed_readers: Vec<u32>,
    readers: Vec<(u32, Viewer)>,
    looking: JoinSet<Look>,
    look_again: bool,
}

impl Default for InUseWatch {
    fn default() -> InUseWatch {
        InUseWatch {
            readings: Vec::new(),
            lineages: Lineages::default(),
            board: UseBoard::default(),
            uses: Vec::new(),
            named: Vec::new(),
            sites: BrowserSites::new(Device::Microphone),
            listed_readers: Vec::new(),
            readers: Vec::new(),
            looking: JoinSet::new(),
            look_again: false,
        }
    }
}

impl InUseWatch {
    pub(in super::super) fn follow(&mut self, model: &Model) {
        let readings = reading::readings(model);
        if readings == self.readings {
            return;
        }
        self.lineages.follow(&readings);
        self.readings = readings;
        if self.readings.is_empty() {
            return self.nothing_read();
        }
        self.look_again = !self.looking.is_empty();
        if !self.look_again {
            self.look();
        }
    }

    fn look(&mut self) {
        let lineages = self.lineages.by_pid().clone();
        self.looking
            .spawn(look::look(self.readings.clone(), lineages));
    }

    fn nothing_read(&mut self) {
        self.looking = JoinSet::new();
        self.look_again = false;
        self.listed_readers.clear();
        self.readers.clear();
        self.take(Vec::new());
    }

    fn take(&mut self, uses: Vec<Use>) {
        self.uses = uses;
        self.sites
            .follow(self.uses.iter().map(|using| &using.viewer));
        self.show_uses();
    }

    fn show_uses(&mut self) {
        self.named = self.sites.named(&self.uses);
        self.board.update(&self.named, Moment::now());
    }

    #[cfg(test)]
    pub(super) fn read_by(readers: Vec<(u32, Viewer)>, named: Vec<Use>) -> InUseWatch {
        InUseWatch {
            named,
            readers,
            ..InUseWatch::default()
        }
    }

    #[must_use]
    pub(in super::super) fn site_reading(&self, node: u32) -> Option<&str> {
        let (_, reader) = self.readers.iter().find(|(read_by, _)| *read_by == node)?;
        let browser = reader.browser.as_ref()?;
        let mut uses = self
            .named
            .iter()
            .filter(|using| using.viewer.browser.as_ref() == Some(browser));
        let site = uses.next()?.viewer.site.as_ref()?;
        uses.next().is_none().then_some(site.name.as_str())
    }

    pub(in super::super) async fn found(&mut self) {
        tokio::select! {
            Some(looked) = self.looking.join_next() => {
                let looked = looked.expect("a look never panics");
                self.take(looked.uses);
                self.listed_readers = looked.listed_readers;
                self.readers = looked.readers;
                if mem::take(&mut self.look_again) {
                    self.look();
                }
            }
            () = self.sites.changed() => self.show_uses(),
        }
    }

    #[must_use]
    pub(in super::super) fn microphones(&self, model: &Model, default: Option<u32>) -> Vec<u32> {
        let live: Vec<u32> = self
            .listed_readers
            .iter()
            .copied()
            .filter(|node| self.readings.iter().any(|reading| reading.node == *node))
            .collect();
        microphones::microphones(model, &live, default)
    }

    #[must_use]
    pub(in super::super) fn next_deadline(&self) -> Option<Instant> {
        self.board.next_deadline()
    }

    pub(in super::super) fn expire(&mut self) {
        self.board.expire(Instant::now());
    }

    #[must_use]
    pub(in super::super) fn view(&self, muted: bool) -> Value {
        json!({"apps": self.board.apps(), "recent": self.board.recent(), "muted": muted})
    }
}

#[must_use]
pub(in super::super) fn nothing_in_use() -> Value {
    json!({"apps": [], "recent": [], "muted": false})
}
