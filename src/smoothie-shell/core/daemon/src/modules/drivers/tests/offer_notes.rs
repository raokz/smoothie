use std::collections::BTreeSet;
use std::sync::Arc;

use rustix::net::{self, AddressFamily, SendFlags, SocketFlags, SocketType};
use tokio::time;

use super::super::notice;
use super::super::offer_notes::{
    Look, LookFailed, fresh_look, look_and_offer, offered_before, remember_offered,
};
use super::super::watches;
use super::*;
use crate::hub::Hub;
use crate::mailbox::CmdError;
use crate::module::{BoxFuture, Ctx, Module};
use crate::options::{Options, Profile};
use crate::util::uevent::Uevents;

const CAMERA: &str = "acpi:OVTI08F4";
const PROMPT: Duration = Duration::from_secs(2);

impl Machine {
    fn places(&self) -> Places {
        Places::under(self.root.clone())
    }

    fn look(&self, known: &BTreeSet<String>) -> Look {
        fresh_look(&self.places(), Kept::default(), known).unwrap()
    }

    fn offered_now(&self) -> Vec<String> {
        offered_ids(&self.look(&BTreeSet::new()))
    }

    fn shown(&self, look: &Look) {
        let ids: BTreeSet<String> = look
            .offers
            .iter()
            .map(|offer| offer.device_id.clone())
            .collect();
        remember_offered(&self.places(), &look.offered_before, &ids).unwrap();
    }
}

fn offered_ids(look: &Look) -> Vec<String> {
    look.offers
        .iter()
        .map(|offer| offer.device_id.clone())
        .collect()
}

#[test]
fn a_reader_seen_for_the_first_time_is_offered_its_driver_once() {
    let machine = reader_laptop("offer-once", false);
    let first = machine.look(&BTreeSet::new());
    assert_eq!(offered_ids(&first), [EGIS]);
    let offer = &first.offers[0];
    let note = notice::offer_note(&offer.device_id, &offer.device_name);
    assert_eq!(
        note["summary"],
        json!("A driver is available for your Egis fingerprint reader")
    );
    assert_eq!(note["key"], json!("smoothie-drivers-offer-usb:1c7a:05a5"));
    assert_eq!(note["actions"][0], json!(["default", "Open"]));
    assert_eq!(note["answer_to"], json!("drivers.note_answered"));

    machine.shown(&first);
    assert!(machine.offered_now().is_empty());
}

#[test]
fn the_record_of_what_was_offered_outlives_a_restart() {
    let machine = reader_laptop("offer-restart", false);
    machine.shown(&machine.look(&BTreeSet::new()));
    let restarted = Places::under(machine.root.clone());
    assert_eq!(
        offered_before(&restarted).unwrap(),
        BTreeSet::from([EGIS.to_string()])
    );
    let again = fresh_look(&restarted, Kept::default(), &BTreeSet::new()).unwrap();
    assert!(again.offers.is_empty());
}

#[test]
fn a_reader_plugged_in_later_is_offered_its_driver() {
    let machine = Machine::new("offer-hotplug");
    machine.kernel("7.3.6-arch1-1", "linux");
    machine.running("7.3.6-arch1-1", "");
    machine.usb("1-1", "046d", "c52b");
    machine.known_readers(false);
    machine.catalog(SHIPPED_CATALOG, 100, &[egis_entry("egis-sdcp")]);
    machine.repo(&[(EGIS_PACKAGE, "1.94.100-1"), ("libfprint", "1.94.100-2")]);
    let at_login = machine.look(&BTreeSet::new());
    assert!(at_login.offers.is_empty());
    assert!(at_login.unoffered_here.is_empty());

    machine.usb("3-6", "1c7a", "05a5");
    machine.usb_interface("3-6", "1.0", None);
    let plugged = machine.look(&at_login.unoffered_here);
    assert_eq!(offered_ids(&plugged), [EGIS]);
}

#[test]
fn a_device_already_looked_at_is_not_read_again_when_something_else_is_plugged_in() {
    let machine = reader_laptop("offer-known", false);
    let first = machine.look(&BTreeSet::new());
    assert_eq!(first.unoffered_here, BTreeSet::from([EGIS.to_string()]));
    let again = machine.look(&first.unoffered_here);
    assert!(again.offers.is_empty());
    assert!(again.kept.is_none());
}

#[test]
fn a_fetched_catalog_that_newly_names_an_attached_device_offers_its_driver() {
    let machine = reader_laptop("offer-catalog", false);
    machine.catalog(SHIPPED_CATALOG, 100, &[]);
    let before = machine.look(&BTreeSet::new());
    assert!(before.offers.is_empty());

    machine.catalog(FETCHED_CATALOG, 200, &[egis_entry("egis-sdcp")]);
    assert_eq!(machine.offered_now(), [EGIS]);
}

#[test]
fn an_installed_driver_is_not_offered() {
    let machine = reader_laptop("offer-installed", false);
    machine.package(EGIS_PACKAGE, BOOTED_AT - 60);
    assert!(machine.offered_now().is_empty());
}

#[test]
fn a_retired_driver_is_not_offered() {
    let machine = reader_laptop("offer-retired", false);
    machine.package(EGIS_PACKAGE, BOOTED_AT - 60);
    machine.catalog(
        SHIPPED_CATALOG,
        100,
        &[egis_entry_from("egis-sdcp", "1.96.0")],
    );
    machine.repo(&[(EGIS_PACKAGE, "1.94.100-1"), ("libfprint", "1.96.0-1")]);
    assert!(machine.offered_now().is_empty());
}

#[test]
fn a_device_a_system_update_brings_support_for_is_not_offered_a_driver() {
    let machine = reader_laptop("offer-update-note", false);
    machine.catalog(
        SHIPPED_CATALOG,
        100,
        &[egis_entry_from("egis-sdcp", "1.96.0")],
    );
    machine.package_at("libfprint", "1.94.100-2", BOOTED_AT - 600);
    machine.repo(&[(EGIS_PACKAGE, "1.94.100-1"), ("libfprint", "1.96.0-1")]);
    assert!(machine.offered_now().is_empty());
}

#[test]
fn a_reader_the_standard_driver_supports_is_not_offered_a_driver() {
    let machine = reader_laptop("offer-stock", true);
    assert!(machine.offered_now().is_empty());
}

struct FakeNotify;

impl Module for FakeNotify {
    fn id(&self) -> &'static str {
        "notify"
    }

    fn run(&self, _ctx: Ctx) -> BoxFuture {
        Box::pin(std::future::pending())
    }
}

fn options() -> Options {
    Options {
        profile: Profile::Test,
        dir: PathBuf::new(),
        socket: PathBuf::new(),
        front: PathBuf::new(),
        pidfile: PathBuf::new(),
        observe: false,
        allow: BTreeSet::new(),
        modules: None,
        die_with_parent: false,
        stall_check: Duration::from_secs(1),
    }
}

fn notify_refusing(running: bool, refused_key: Option<String>) -> Hub {
    let hub = Hub::new(&options());
    let fake: Arc<dyn Module> = Arc::new(FakeNotify);
    hub.declare_module(&fake);
    let mailbox = hub.mailbox("notify").unwrap();
    mailbox.set_running(running);
    tokio::spawn(async move {
        loop {
            let cmd = mailbox.recv().await;
            if refused_key.as_deref() == cmd.args["key"].as_str() {
                cmd.reply.err(CmdError::new("busy", "full".to_string()));
            } else {
                cmd.reply.ok(json!({"id": 1}));
            }
        }
    });
    hub
}

fn offer_key(device_id: &str) -> String {
    notice::offer_note(device_id, "")["key"]
        .as_str()
        .unwrap()
        .to_string()
}

async fn offered_with(hub: &Hub, machine: &Machine, known: &BTreeSet<String>) -> Look {
    look_and_offer(
        Some(hub.clone()),
        machine.places(),
        Kept::default(),
        known.clone(),
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn a_driver_offer_is_remembered_once_notify_took_the_note() {
    let machine = reader_laptop("offer-taken", false);
    let hub = notify_refusing(true, None);
    let look = offered_with(&hub, &machine, &BTreeSet::new()).await;
    assert_eq!(offered_ids(&look), [EGIS]);
    assert_eq!(
        offered_before(&machine.places()).unwrap(),
        BTreeSet::from([EGIS.to_string()])
    );
}

#[tokio::test]
async fn a_note_notify_could_not_take_is_offered_again_on_the_next_look() {
    let machine = reader_laptop("offer-restarting", false);
    let hub = notify_refusing(false, None);
    let first = offered_with(&hub, &machine, &BTreeSet::new()).await;
    assert_eq!(offered_ids(&first), [EGIS]);
    assert!(offered_before(&machine.places()).unwrap().is_empty());
    assert!(first.unoffered_here.is_empty());
    assert_eq!(offered_ids(&machine.look(&first.unoffered_here)), [EGIS]);
}

#[tokio::test]
async fn notes_notify_took_are_remembered_when_another_one_fails() {
    let machine = reader_laptop("offer-one-fails", false);
    machine.acpi("OVTI08F4:00", "OVTI08F4", "15");
    machine.catalog(
        SHIPPED_CATALOG,
        100,
        &[
            egis_entry("egis-sdcp"),
            camera_entry("ipu7", "acpi = [\"OVTI08F4\"]", "ov08x40"),
        ],
    );
    machine.repo(&[
        (EGIS_PACKAGE, "1.94.100-1"),
        ("libfprint", "1.94.100-2"),
        ("smoothie-camera", "1.0-1"),
    ]);
    let hub = notify_refusing(true, Some(offer_key(CAMERA)));
    let look = offered_with(&hub, &machine, &BTreeSet::new()).await;
    assert_eq!(look.offers.len(), 2);
    assert_eq!(
        offered_before(&machine.places()).unwrap(),
        BTreeSet::from([EGIS.to_string()])
    );
    assert!(!look.unoffered_here.contains(CAMERA));
    assert_eq!(offered_ids(&machine.look(&look.unoffered_here)), [CAMERA]);
}

#[tokio::test]
async fn a_record_that_can_not_be_read_offers_nothing_and_is_left_as_it_is() {
    let machine = reader_laptop("offer-unreadable", false);
    let record = machine.places().offered_record().to_path_buf();
    fs::create_dir_all(&record).unwrap();
    let hub = notify_refusing(true, None);
    let looked = look_and_offer(
        Some(hub),
        machine.places(),
        Kept::default(),
        BTreeSet::new(),
    )
    .await;
    assert!(matches!(looked, Err(LookFailed::Record(_))));
    assert!(record.is_dir());
}

#[tokio::test]
async fn a_pci_device_added_with_no_driver_to_bind_is_a_device_change() {
    let (sender, receiver) = net::socketpair(
        AddressFamily::UNIX,
        SocketType::DGRAM,
        SocketFlags::CLOEXEC,
        None,
    )
    .unwrap();
    let uevents = Uevents::from_socket(receiver).unwrap();
    net::send(
        &sender,
        b"add@/devices/pci0000:00/0000:00:05.0\0ACTION=add\0SUBSYSTEM=pci\0",
        SendFlags::empty(),
    )
    .unwrap();
    time::timeout(PROMPT, watches::next_device_change(Some(&uevents)))
        .await
        .expect("a PCI device added is seen")
        .unwrap();
}
