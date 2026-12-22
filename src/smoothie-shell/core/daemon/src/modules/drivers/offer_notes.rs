use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::io;
use std::io::ErrorKind;
use std::mem;
use std::path::PathBuf;

use tokio::task::{JoinError, JoinHandle};

use super::attached;
use super::catalog::Catalog;
use super::catalog_devices;
use super::choice::Action;
use super::facts::{Facts, Kept};
use super::notice;
use super::pci_function;
use super::places::Places;
use super::watches::Watched;
use crate::hub::Hub;
use crate::module::Ctx;
use crate::util::atomic_file::{Link, write_atomically};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Due {
    NewDevices,
    Everything,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct DriverOffer {
    pub(super) device_id: String,
    pub(super) device_name: String,
}

#[derive(Debug, thiserror::Error)]
#[error("reading {}: {source}", path.display())]
pub(super) struct RecordUnreadable {
    path: PathBuf,
    source: io::Error,
}

#[derive(Debug, thiserror::Error)]
pub(super) enum LookFailed {
    #[error(transparent)]
    Record(#[from] RecordUnreadable),
    #[error("looking for drivers to offer: {0}")]
    Task(#[from] JoinError),
}

#[derive(Debug, Default)]
pub(super) struct Look {
    pub(super) offers: Vec<DriverOffer>,
    pub(super) offered_before: BTreeSet<String>,
    pub(super) unoffered_here: BTreeSet<String>,
    pub(super) kept: Option<Kept>,
}

pub(super) struct OfferNotes {
    unoffered_here: BTreeSet<String>,
    due: Option<Due>,
    record_unreadable: bool,
    pub(super) looking: Option<JoinHandle<Result<Look, LookFailed>>>,
}

impl Default for OfferNotes {
    fn default() -> OfferNotes {
        OfferNotes {
            unoffered_here: BTreeSet::new(),
            due: Some(Due::Everything),
            record_unreadable: false,
            looking: None,
        }
    }
}

impl OfferNotes {
    fn want(&mut self, due: Due) {
        self.due = self.due.max(Some(due));
    }

    pub(super) fn want_after(&mut self, watched: Watched) {
        match watched {
            Watched::Trial => {}
            Watched::Catalog | Watched::Packages => self.want(Due::Everything),
            Watched::Devices => self.want(Due::NewDevices),
        }
    }

    #[must_use]
    pub(super) fn ready_to_look(&self) -> bool {
        self.due.is_some() && self.looking.is_none()
    }

    pub(super) fn start_looking(&mut self, ctx: &Ctx, places: &Places, kept: Kept) {
        let known = match self.due.take() {
            Some(Due::NewDevices) => self.unoffered_here.clone(),
            Some(Due::Everything) | None => BTreeSet::new(),
        };
        let hub = ctx.acting().is_ok().then(|| ctx.hub.clone());
        self.looking = Some(ctx.spawn(look_and_offer(hub, places.clone(), kept, known)));
    }

    pub(super) fn looked(
        &mut self,
        looked: Result<Result<Look, LookFailed>, JoinError>,
    ) -> Option<Kept> {
        self.looking = None;
        match looked.unwrap_or_else(|error| Err(LookFailed::Task(error))) {
            Ok(look) => {
                self.record_unreadable = false;
                self.unoffered_here = look.unoffered_here;
                look.kept
            }
            Err(error @ LookFailed::Record(_)) => {
                if !mem::replace(&mut self.record_unreadable, true) {
                    log::warn!("drivers: offering nothing: {error}");
                }
                None
            }
            Err(error @ LookFailed::Task(_)) => {
                log::warn!("drivers: {error}");
                None
            }
        }
    }
}

pub(super) async fn look_and_offer(
    hub: Option<Hub>,
    places: Places,
    kept: Kept,
    known: BTreeSet<String>,
) -> Result<Look, LookFailed> {
    let reading = places.clone();
    let mut look =
        tokio::task::spawn_blocking(move || fresh_look(&reading, kept, &known)).await??;
    let Some(hub) = hub else {
        for offer in &look.offers {
            log::info!(
                "drivers (observing): would offer a driver for {}",
                offer.device_id
            );
        }
        return Ok(look);
    };
    let posted = posted_offers(&hub, &look.offers).await;
    for offer in &look.offers {
        if !posted.contains(&offer.device_id) {
            look.unoffered_here.remove(&offer.device_id);
        }
    }
    let before = look.offered_before.clone();
    let remembered =
        tokio::task::spawn_blocking(move || remember_offered(&places, &before, &posted)).await?;
    if let Err(error) = remembered {
        log::warn!("drivers: remembering the drivers offered: {error}");
    }
    Ok(look)
}

pub(super) fn fresh_look(
    places: &Places,
    kept: Kept,
    known: &BTreeSet<String>,
) -> Result<Look, RecordUnreadable> {
    let offered_before = offered_before(places)?;
    let unoffered_here = unoffered_catalog_devices(places, &offered_before);
    if unoffered_here.is_subset(known) {
        return Ok(Look {
            offered_before,
            unoffered_here,
            ..Look::default()
        });
    }
    let facts = Facts::read(places, true, HashSet::new(), kept);
    let offers = install_offers(&facts)
        .into_iter()
        .filter(|offer| !offered_before.contains(&offer.device_id))
        .collect();
    Ok(Look {
        offers,
        offered_before,
        unoffered_here,
        kept: Some(facts.kept()),
    })
}

fn unoffered_catalog_devices(places: &Places, offered: &BTreeSet<String>) -> BTreeSet<String> {
    let catalog = Catalog::read(places.catalogs());
    if catalog.entries.is_empty() {
        return BTreeSet::new();
    }
    let root = places.system("/");
    let grouped = pci_function::grouped_functions(&root);
    attached::catalog_matches(&root, &catalog, &grouped)
        .into_iter()
        .map(|attached| attached.device_id)
        .filter(|device_id| !offered.contains(device_id))
        .collect()
}

fn install_offers(facts: &Facts) -> Vec<DriverOffer> {
    catalog_devices::devices(facts)
        .into_iter()
        .filter(|device| {
            device
                .choices
                .iter()
                .any(|choice| choice.action == Some(Action::Install) && choice.waits_to_be_chosen())
        })
        .map(|device| DriverOffer {
            device_id: device.id,
            device_name: device.name,
        })
        .collect()
}

pub(super) fn offered_before(places: &Places) -> Result<BTreeSet<String>, RecordUnreadable> {
    match fs::read_to_string(places.offered_record()) {
        Ok(text) => Ok(text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(String::from)
            .collect()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(BTreeSet::new()),
        Err(source) => Err(RecordUnreadable {
            path: places.offered_record().to_path_buf(),
            source,
        }),
    }
}

pub(super) fn remember_offered(
    places: &Places,
    before: &BTreeSet<String>,
    posted: &BTreeSet<String>,
) -> io::Result<()> {
    if posted.is_subset(before) {
        return Ok(());
    }
    let mut text = String::new();
    for device_id in before.union(posted) {
        text.push_str(device_id);
        text.push('\n');
    }
    write_atomically(places.offered_record(), text.as_bytes(), Link::Replace)
}

async fn posted_offers(hub: &Hub, offers: &[DriverOffer]) -> BTreeSet<String> {
    let mut posted = BTreeSet::new();
    for offer in offers {
        let note = notice::offer_note(&offer.device_id, &offer.device_name);
        match hub.ask("notify.post", note).await {
            Ok(Ok(_)) => {
                posted.insert(offer.device_id.clone());
            }
            Ok(Err(error)) => log::info!(
                "drivers: offering a driver for {}: {}",
                offer.device_id,
                error.msg
            ),
            Err(_) => log::info!(
                "drivers: offering a driver for {}: notify gave no answer",
                offer.device_id
            ),
        }
    }
    posted
}
