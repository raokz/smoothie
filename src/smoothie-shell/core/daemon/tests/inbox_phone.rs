#![expect(
    clippy::unwrap_used,
    reason = "a test stops at the first value it didn't expect, at the line that met it"
)]

pub mod common;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use common::{Bus, BusKind, Core, LONG_WAIT, eventually, snap};
use serde_json::json;
use smoothie_core_proto::Role;
use zbus::zvariant::{OwnedValue, Value as BusValue};

type Log = Arc<Mutex<Vec<String>>>;
type Dict = HashMap<String, OwnedValue>;

struct Phone {
    log: Log,
    chats: bool,
    call: Dict,
}

fn said(value: impl Into<BusValue<'static>>) -> OwnedValue {
    OwnedValue::try_from(value.into()).unwrap()
}

fn ringing() -> Dict {
    HashMap::from([
        ("id".to_string(), said("k1")),
        ("state".to_string(), said("ringing")),
        ("name".to_string(), said("A Person")),
        ("line".to_string(), said("+1 555 0100")),
        ("phone".to_string(), said(true)),
        ("answer".to_string(), said(true)),
        ("decline".to_string(), said(true)),
    ])
}

impl Phone {
    fn log(&self, method: &str) {
        self.log.lock().unwrap().push(method.into());
    }
}

#[zbus::interface(name = "org.smoothie.Inbox1")]
impl Phone {
    fn answer(&self) {
        self.log("Answer");
    }
    fn hang_up(&self) {
        self.log("HangUp");
    }
    fn list_chats(&self, _limit: u32, _search: &str) -> Vec<(String, String)> {
        self.log("ListChats");
        Vec::new()
    }
    fn get_chat(&self, _chat: &str) -> Dict {
        self.log("GetChat");
        HashMap::new()
    }
    #[zbus(property)]
    fn state(&self) -> String {
        "connected".into()
    }
    #[zbus(property)]
    fn unread(&self) -> u32 {
        0
    }
    #[zbus(property)]
    fn account(&self) -> String {
        "Pixel".into()
    }
    #[zbus(property)]
    fn chats(&self) -> bool {
        self.chats
    }
    #[zbus(property)]
    fn call(&self) -> Dict {
        self.call
            .iter()
            .map(|(k, v)| (k.clone(), v.try_clone().unwrap()))
            .collect()
    }
}

async fn serve(address: &str, phone: Phone) -> zbus::Connection {
    zbus::connection::Builder::address(address)
        .unwrap()
        .name("org.smoothie.Inbox.Phone")
        .unwrap()
        .serve_at("/org/smoothie/Inbox", phone)
        .unwrap()
        .build()
        .await
        .unwrap()
}

#[test]
fn a_service_without_chats_only_brings_its_call() {
    let bus = Bus::start(BusKind::Session);
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let log: Log = Arc::default();
    let _phone = rt.block_on(serve(
        &bus.address,
        Phone {
            log: Arc::clone(&log),
            chats: false,
            call: ringing(),
        },
    ));
    let core = Core::start_with(
        &["--modules", "inbox"],
        &[("DBUS_SESSION_BUS_ADDRESS", bus.address.as_str())],
    );

    eventually(LONG_WAIT, || {
        snap(&core.socket(), "inbox.call")["service"] == "Phone"
    });
    let call = snap(&core.socket(), "inbox.call");
    assert_eq!(
        (&call["service_name"], &call["line"], &call["phone"]),
        (&json!("Pixel"), &json!("+1 555 0100"), &json!(true))
    );
    assert_eq!(snap(&core.socket(), "inbox.services"), json!([]));
    assert_eq!(snap(&core.socket(), "inbox.bar")["on"], false);
    assert_eq!(snap(&core.socket(), "inbox.bar")["state"], "quiet");
    assert_eq!(snap(&core.socket(), "inbox.recent"), json!([]));

    let mut ui = core.client(Role::Ui);
    for verb in ["inbox.call_answer", "inbox.call_hang_up"] {
        ui.call(verb, json!({"service": "Phone"})).unwrap().unwrap();
    }
    eventually(LONG_WAIT, || log.lock().unwrap().len() >= 2);
    assert_eq!(*log.lock().unwrap(), ["Answer", "HangUp"]);
}
