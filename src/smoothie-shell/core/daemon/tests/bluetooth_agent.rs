#![expect(
    clippy::unwrap_used,
    reason = "a test stops at the first value it didn't expect, at the line that met it"
)]

pub mod common;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use common::{Bus, BusKind, Core, LONG_WAIT, eventually, snap};
use serde_json::{Value, json};
use smoothie_core_proto::client::{CallError, Client};
use smoothie_core_proto::{Role, ToCore};
use tokio::runtime::Runtime;
use zbus::Connection;
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue};

const ADAPTER_PATH: &str = "/org/bluez/hci0";
const AGENT: &str = "/com/smoothielinux/shell/bluetooth_agent";
const CAR_PATH: &str = "/org/bluez/hci0/dev_C4";
const SPEAKER_PATH: &str = "/org/bluez/hci0/dev_5E";
const SPEAKER_NEW_PATH: &str = "/org/bluez/hci0/dev_7A";
const STRANGER_PATH: &str = "/org/bluez/hci0/dev_57";
const HEADSET_PATH: &str = "/org/bluez/hci0/dev_A2";
const AUDIO_SINK: &str = "0000110b-0000-1000-8000-00805f9b34fb";
const CAR_CODE: u32 = 150_955;
const REGISTERED: &str = "RegisterAgent /com/smoothielinux/shell/bluetooth_agent KeyboardDisplay";
const REJECTED: &str = "org.bluez.Error.Rejected";
const LOG_POLL: Duration = Duration::from_millis(20);

type Log = Arc<Mutex<Vec<String>>>;

fn logged(log: &Log, line: String) {
    log.lock().unwrap().push(line);
}

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.bluez.Error")]
enum BluezError {
    #[zbus(error)]
    ZBus(zbus::Error),
    Failed(String),
    AuthenticationCanceled(String),
}

#[derive(Clone, Copy)]
enum OnConnect {
    AsksForACode,
    AsksToAuthorize,
    KeyMissing,
}

struct Adapter(Log);
#[zbus::interface(name = "org.bluez.Adapter1")]
#[expect(
    clippy::unused_self,
    reason = "zbus serves a fake's methods and properties through &self"
)]
impl Adapter {
    #[zbus(property)]
    fn powered(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn discovering(&self) -> bool {
        false
    }
    fn start_discovery(&self) {}
    fn stop_discovery(&self) {}
    #[expect(
        clippy::needless_pass_by_value,
        reason = "zbus hands a method its arguments owned"
    )]
    fn set_discovery_filter(&self, filter: HashMap<String, OwnedValue>) {
        logged(&self.0, format!("SetDiscoveryFilter {}", filter.len()));
    }
    async fn remove_device(
        &self,
        device: OwnedObjectPath,
        #[zbus(object_server)] server: &zbus::ObjectServer,
    ) {
        logged(&self.0, format!("RemoveDevice {device}"));
        server.remove::<Device, _>(device.as_str()).await.unwrap();
    }
}

struct Device {
    log: Log,
    default_agent: Arc<Mutex<Option<String>>>,
    name: &'static str,
    paired: bool,
    on_connect: OnConnect,
}
#[zbus::interface(name = "org.bluez.Device1")]
#[expect(
    clippy::unused_self,
    reason = "zbus serves a fake's methods and properties through &self"
)]
impl Device {
    #[zbus(property)]
    fn adapter(&self) -> OwnedObjectPath {
        OwnedObjectPath::try_from(ADAPTER_PATH).unwrap()
    }
    #[zbus(property)]
    fn name(&self) -> String {
        self.name.into()
    }
    #[zbus(property)]
    fn address(&self) -> String {
        "AA:BB:CC:DD:EE:FF".into()
    }
    #[zbus(property)]
    fn icon(&self) -> String {
        "audio-card".into()
    }
    #[zbus(property)]
    fn paired(&self) -> bool {
        self.paired
    }
    #[zbus(property)]
    fn trusted(&self) -> bool {
        self.paired
    }
    #[zbus(property)]
    fn set_trusted(&mut self, trusted: bool) {
        logged(&self.log, format!("Set Trusted {trusted} {}", self.name));
    }
    #[zbus(property)]
    fn connected(&self) -> bool {
        false
    }
    fn cancel_pairing(&self) {}
    fn disconnect(&self) {}
    async fn connect(
        &self,
        #[zbus(header)] header: zbus::message::Header<'_>,
        #[zbus(connection)] conn: &Connection,
    ) -> Result<(), BluezError> {
        let device = header.path().unwrap().to_owned();
        let default_agent = self.default_agent.lock().unwrap().clone();
        match self.on_connect {
            OnConnect::KeyMissing => Err(BluezError::Failed("br-connection-key-missing".into())),
            OnConnect::AsksForACode if !self.paired => Ok(()),
            OnConnect::AsksToAuthorize => {
                let authorized = answered(
                    conn,
                    default_agent,
                    "AuthorizeService",
                    &(device, AUDIO_SINK),
                )
                .await;
                logged(&self.log, format!("Connect {} {authorized}", self.name));
                match authorized {
                    "confirmed" => Ok(()),
                    _ => Err(BluezError::Failed("br-connection-refused".into())),
                }
            }
            OnConnect::AsksForACode => {
                let confirmed = answered(
                    conn,
                    default_agent,
                    "RequestConfirmation",
                    &(device, CAR_CODE),
                )
                .await;
                logged(&self.log, format!("Connect {} {confirmed}", self.name));
                match confirmed {
                    "confirmed" => Ok(()),
                    _ => Err(BluezError::Failed("br-connection-key-missing".into())),
                }
            }
        }
    }
    async fn pair(
        &self,
        #[zbus(header)] header: zbus::message::Header<'_>,
        #[zbus(connection)] conn: &Connection,
    ) -> Result<(), BluezError> {
        let device = header.path().unwrap().to_owned();
        let bonding_agent = header.sender().map(ToString::to_string);
        let confirmed = answered(
            conn,
            bonding_agent,
            "RequestConfirmation",
            &(device, CAR_CODE),
        )
        .await;
        logged(&self.log, format!("Pair {} {confirmed}", self.name));
        match confirmed {
            "confirmed" => Ok(()),
            _ => Err(BluezError::AuthenticationCanceled("refused".into())),
        }
    }
}

async fn answered<B>(
    conn: &Connection,
    agent_owner: Option<String>,
    method: &str,
    body: &B,
) -> &'static str
where
    B: serde::Serialize + zbus::zvariant::DynamicType,
{
    let answer = conn
        .call_method(agent_owner, AGENT, Some("org.bluez.Agent1"), method, body)
        .await;
    if answer.is_ok() {
        "confirmed"
    } else {
        "refused"
    }
}

struct AgentManager {
    log: Log,
    owner: Arc<Mutex<Option<String>>>,
}
#[zbus::interface(name = "org.bluez.AgentManager1")]
impl AgentManager {
    #[expect(
        clippy::needless_pass_by_value,
        reason = "zbus hands a method its arguments owned"
    )]
    fn register_agent(
        &self,
        #[zbus(header)] header: zbus::message::Header<'_>,
        agent: ObjectPath<'_>,
        capability: String,
    ) {
        *self.owner.lock().unwrap() = header.sender().map(ToString::to_string);
        logged(&self.log, format!("RegisterAgent {agent} {capability}"));
    }
    #[expect(
        clippy::needless_pass_by_value,
        reason = "zbus hands a method its arguments owned"
    )]
    fn request_default_agent(&self, agent: ObjectPath<'_>) {
        logged(&self.log, format!("RequestDefaultAgent {agent}"));
    }
    #[expect(
        clippy::needless_pass_by_value,
        reason = "zbus hands a method its arguments owned"
    )]
    fn unregister_agent(&self, agent: ObjectPath<'_>) {
        logged(&self.log, format!("UnregisterAgent {agent}"));
    }
}

struct Bluez {
    address: String,
    log: Log,
    agent_owner: Arc<Mutex<Option<String>>>,
    conn: Option<Connection>,
    runtime: Runtime,
}

impl Bluez {
    fn start(bus: &Bus) -> Bluez {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let mut bluez = Bluez {
            address: bus.address.clone(),
            log: Arc::default(),
            agent_owner: Arc::default(),
            conn: None,
            runtime,
        };
        bluez.serve();
        bluez
    }

    fn serve(&mut self) {
        let adapter = Adapter(Arc::clone(&self.log));
        let manager = AgentManager {
            log: Arc::clone(&self.log),
            owner: Arc::clone(&self.agent_owner),
        };
        let conn = self.runtime.block_on(async {
            zbus::connection::Builder::address(self.address.as_str())
                .unwrap()
                .serve_at("/", zbus::fdo::ObjectManager)
                .unwrap()
                .serve_at(ADAPTER_PATH, adapter)
                .unwrap()
                .serve_at("/org/bluez", manager)
                .unwrap()
                .name("org.bluez")
                .unwrap()
                .build()
                .await
                .unwrap()
        });
        self.conn = Some(conn);
        self.add(CAR_PATH, "Car", true, OnConnect::AsksForACode);
        self.add(SPEAKER_PATH, "Speaker", true, OnConnect::KeyMissing);
        self.add(STRANGER_PATH, "Stranger", false, OnConnect::AsksForACode);
        self.add(HEADSET_PATH, "Headset", true, OnConnect::AsksToAuthorize);
    }

    fn add(&self, path: &str, name: &'static str, paired: bool, on_connect: OnConnect) {
        let device = Device {
            log: Arc::clone(&self.log),
            default_agent: Arc::clone(&self.agent_owner),
            name,
            paired,
            on_connect,
        };
        let server = self.conn.as_ref().unwrap().object_server();
        self.runtime.block_on(server.at(path, device)).unwrap();
    }

    fn restart(&mut self) {
        let conn = self.conn.take().unwrap();
        self.runtime
            .block_on(conn.release_name("org.bluez"))
            .unwrap();
        drop(conn);
        self.serve();
    }

    fn count(&self, line: &str) -> usize {
        self.log
            .lock()
            .unwrap()
            .iter()
            .filter(|l| *l == line)
            .count()
    }

    fn wait_for_count(&self, line: &str, wanted: usize) {
        let deadline = Instant::now() + LONG_WAIT;
        while self.count(line) < wanted && Instant::now() < deadline {
            thread::sleep(LOG_POLL);
        }
        assert_eq!(
            self.count(line),
            wanted,
            "{line}: {:?}",
            self.log.lock().unwrap()
        );
    }

    fn wait_for(&self, line: &str) {
        self.wait_for_count(line, 1);
    }

    fn refusal_unprompted(&self, device: &str) -> Option<String> {
        let owner = self.agent_owner.lock().unwrap().clone();
        let path = ObjectPath::try_from(device).unwrap();
        self.runtime
            .block_on(self.conn.as_ref().unwrap().call_method(
                owner,
                AGENT,
                Some("org.bluez.Agent1"),
                "RequestConfirmation",
                &(path, CAR_CODE),
            ))
            .err()
            .map(|error| match error {
                zbus::Error::MethodError(name, _, _) => name.to_string(),
                other => other.to_string(),
            })
    }
}

struct Pending {
    client: Client,
    id: String,
}

impl Pending {
    fn send(core: &Core, verb: &str, args: Value) -> Pending {
        let mut client = core.client(Role::Ctl);
        let id = format!("pending-{verb}");
        client
            .send(&ToCore::Cmd {
                id: Some(id.clone()),
                verb: verb.into(),
                args,
            })
            .unwrap();
        Pending { client, id }
    }

    fn answer(mut self) -> Result<Value, CallError> {
        self.client.reply(&self.id).unwrap()
    }
}

fn topic(core: &Core, name: &str) -> Value {
    snap(&core.socket(), name)
}

fn prompt_of(core: &Core, kind: &str) -> Value {
    let mut found = Value::Null;
    eventually(LONG_WAIT, || {
        found = topic(core, "prompts")
            .as_array()
            .and_then(|rows| rows.iter().find(|p| p["kind"] == kind).cloned())
            .unwrap_or(Value::Null);
        !found.is_null()
    });
    found
}

fn no_prompts(core: &Core) -> bool {
    topic(core, "prompts").as_array().is_some_and(Vec::is_empty)
}

fn row_of(core: &Core, id: &str) -> Value {
    topic(core, "bluetooth.devices")
        .as_array()
        .and_then(|rows| rows.iter().find(|r| r["id"] == id).cloned())
        .unwrap_or(Value::Null)
}

fn start(bus: &Bus) -> (Core, Client) {
    let core = Core::start_with(
        &["--modules", "bluetooth"],
        &[("DBUS_SYSTEM_BUS_ADDRESS", &bus.address)],
    );
    let mut ui = core.client(Role::Ui);
    ui.call("ui.shown", json!({"surfaces": ["bluetooth"]}))
        .unwrap()
        .unwrap();
    eventually(LONG_WAIT, || !row_of(&core, CAR_PATH).is_null());
    (core, ui)
}

#[test]
fn the_agent_is_registered_whenever_bluez_appears_and_never_asks_to_be_default() {
    let bus = Bus::start(BusKind::System);
    let mut bluez = Bluez::start(&bus);
    let (core, _ui) = start(&bus);
    bluez.wait_for(REGISTERED);
    bluez.restart();
    bluez.wait_for_count(REGISTERED, 2);
    let log = bluez.log.lock().unwrap().clone();
    assert!(
        !log.iter().any(|l| l.starts_with("RequestDefaultAgent")),
        "{log:?}"
    );
    drop(core);
}

#[test]
fn a_paired_device_asking_for_a_code_while_connecting_is_asked_in_the_panel() {
    let bus = Bus::start(BusKind::System);
    let bluez = Bluez::start(&bus);
    let (core, mut ui) = start(&bus);
    bluez.wait_for(REGISTERED);
    let connect = Pending::send(&core, "bluetooth.connect", json!({"device": CAR_PATH}));
    let asked = prompt_of(&core, "bt.confirm");
    assert_eq!(
        (
            asked["device"].as_str(),
            asked["code"].as_str(),
            asked["again"].as_bool()
        ),
        (Some(CAR_PATH), Some("150955"), Some(true))
    );
    assert_eq!(
        bluez.refusal_unprompted(STRANGER_PATH).as_deref(),
        Some(REJECTED)
    );
    ui.call("prompt.answer", json!({"id": asked["id"]}))
        .unwrap()
        .unwrap();
    assert_eq!(connect.answer().unwrap(), json!({"connected": true}));
    bluez.wait_for("Connect Car confirmed");
    assert!(no_prompts(&core));
}

#[test]
fn a_code_nobody_here_asked_for_is_refused_without_a_prompt() {
    let bus = Bus::start(BusKind::System);
    let bluez = Bluez::start(&bus);
    let (core, _ui) = start(&bus);
    bluez.wait_for(REGISTERED);
    assert_eq!(
        bluez.refusal_unprompted(STRANGER_PATH).as_deref(),
        Some(REJECTED)
    );
    assert_eq!(
        bluez.refusal_unprompted(CAR_PATH).as_deref(),
        Some(REJECTED)
    );
    assert!(no_prompts(&core));
}

#[test]
fn a_connecting_device_is_not_authorised_to_use_a_service() {
    let bus = Bus::start(BusKind::System);
    let bluez = Bluez::start(&bus);
    let (core, mut ui) = start(&bus);
    bluez.wait_for(REGISTERED);
    let connected = ui
        .call("bluetooth.connect", json!({"device": HEADSET_PATH}))
        .unwrap()
        .unwrap();
    assert_eq!(connected["connected"].as_bool(), Some(false));
    bluez.wait_for("Connect Headset refused");
    assert!(no_prompts(&core));
}

#[test]
fn pairing_again_is_refused_while_a_pairing_is_under_way() {
    let bus = Bus::start(BusKind::System);
    let bluez = Bluez::start(&bus);
    let (core, mut ui) = start(&bus);
    bluez.wait_for(REGISTERED);
    let pair = Pending::send(&core, "bluetooth.pair", json!({"device": STRANGER_PATH}));
    let asked = prompt_of(&core, "bt.confirm");
    let refused = ui
        .call("bluetooth.pair_again", json!({"device": SPEAKER_PATH}))
        .unwrap()
        .unwrap_err();
    assert_eq!(refused.code, "busy");
    ui.call("prompt.cancel", json!({"id": asked["id"]}))
        .unwrap()
        .unwrap();
    pair.answer().unwrap();
    assert_eq!(bluez.count(&format!("RemoveDevice {SPEAKER_PATH}")), 0);
}

#[test]
fn a_device_that_forgot_this_computer_is_paired_again_once_found() {
    let bus = Bus::start(BusKind::System);
    let bluez = Bluez::start(&bus);
    let (core, mut ui) = start(&bus);
    bluez.wait_for(REGISTERED);
    let connected = ui
        .call("bluetooth.connect", json!({"device": SPEAKER_PATH}))
        .unwrap()
        .unwrap();
    assert_eq!(
        connected,
        json!({"connected": false, "error": "It forgot this computer", "forgot": true})
    );
    let row = row_of(&core, SPEAKER_PATH);
    assert_eq!(
        (row["forgot"].as_bool(), row["sub"].as_str()),
        (Some(true), Some("It forgot this computer"))
    );
    ui.call("bluetooth.pair_again", json!({"device": SPEAKER_PATH}))
        .unwrap()
        .unwrap();
    bluez.wait_for(&format!("RemoveDevice {SPEAKER_PATH}"));
    eventually(LONG_WAIT, || {
        topic(&core, "bluetooth")["note"] == "Put “Speaker” in pairing mode to pair it again."
    });
    bluez.add(SPEAKER_PATH, "Speaker", false, OnConnect::AsksForACode);
    let asked = prompt_of(&core, "bt.confirm");
    assert_eq!(asked["again"].as_bool(), Some(false));
    ui.call("prompt.answer", json!({"id": asked["id"]}))
        .unwrap()
        .unwrap();
    bluez.wait_for("Pair Speaker confirmed");
    bluez.wait_for("Set Trusted true Speaker");
    eventually(LONG_WAIT, || topic(&core, "bluetooth")["note"].is_null());
}

#[test]
fn a_device_of_the_same_name_elsewhere_is_left_for_the_user_to_pick() {
    let bus = Bus::start(BusKind::System);
    let bluez = Bluez::start(&bus);
    let (core, mut ui) = start(&bus);
    bluez.wait_for(REGISTERED);
    ui.call("bluetooth.connect", json!({"device": SPEAKER_PATH}))
        .unwrap()
        .unwrap();
    ui.call("bluetooth.pair_again", json!({"device": SPEAKER_PATH}))
        .unwrap()
        .unwrap();
    eventually(LONG_WAIT, || !topic(&core, "bluetooth")["note"].is_null());
    bluez.add(SPEAKER_NEW_PATH, "Speaker", false, OnConnect::AsksForACode);
    let mut row = Value::Null;
    eventually(LONG_WAIT, || {
        row = row_of(&core, SPEAKER_NEW_PATH);
        !row.is_null()
    });
    assert_eq!(row["busy"], Value::Null);
    ui.call("bluetooth.cancel_pair", json!({}))
        .unwrap()
        .unwrap();
    eventually(LONG_WAIT, || topic(&core, "bluetooth")["note"].is_null());
    assert_eq!(bluez.count("Pair Speaker confirmed"), 0);
}
