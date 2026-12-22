#![expect(
    clippy::unwrap_used,
    reason = "a test stops at the first value it didn't expect, at the line that met it"
)]

pub mod common;

use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

use common::{Core, SHORT_WAIT, eventually, is_published_snap, next, snap, until};
use serde_json::{Value, json};
use smoothie_core_proto::client::Client;
use smoothie_core_proto::mirror::Mirror;
use smoothie_core_proto::{FromCore, ListOp, Msg, Role};

const CLIENTS_SETTLED: Duration = Duration::from_millis(600);

fn scratch(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("smoothie-core-fake-{}-{name}", std::process::id()));
    common::remove_dir_if_present(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn theme_follows_the_colours_file() {
    let home = scratch("theme");
    let dir = home.join("smoothie/theme");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("colors.css"),
        "@define-color bg #2E3440;\n@define-color orange #D08770;\n",
    )
    .unwrap();
    let core = Core::start_with(
        &["--modules", "theme"],
        &[("XDG_CONFIG_HOME", home.to_str().unwrap())],
    );
    let mut c = core.client(Role::Ctl);
    c.sub(&["theme"]).unwrap().unwrap();
    let mut m = Mirror::new();
    m.apply(&until(&mut c, SHORT_WAIT, is_published_snap))
        .unwrap();
    let t = m.get("theme").unwrap().clone();
    assert_eq!(t["colors"]["orange"], "#D08770");
    assert_eq!(t["colors"]["fg"], "#D8DEE9", "the fallback");
    assert_eq!(t["dark"], true);
    std::fs::write(
        dir.join("colors.css.tmp"),
        "@define-color bg #ECEFF4;\n@define-color orange #D08770;\n",
    )
    .unwrap();
    std::fs::rename(dir.join("colors.css.tmp"), dir.join("colors.css")).unwrap();
    let msg = until(&mut c, Duration::from_secs(3), |m| {
        matches!(m, FromCore::Set { .. })
    });
    m.apply(&msg).unwrap();
    let FromCore::Set { data, .. } = &msg else {
        unreachable!()
    };
    assert_eq!(
        data["colors"],
        json!({"bg": "#ECEFF4"}),
        "only what changed travels"
    );
    assert_eq!(m.get("theme").unwrap()["dark"], false);
    common::remove_dir_if_present(&home);
}

struct FakeHypr {
    state: Arc<Mutex<Value>>,
    queries: Arc<AtomicUsize>,
    clients_queries: Arc<AtomicUsize>,
    events: mpsc::Sender<String>,
}

fn answer_queries(
    req: UnixListener,
    st: Arc<Mutex<Value>>,
    q: Arc<AtomicUsize>,
    cq: Arc<AtomicUsize>,
) {
    thread::spawn(move || {
        for s in req.incoming().flatten() {
            let mut s = s;
            let mut buf = [0u8; 256];
            let n = s.read(&mut buf).unwrap_or(0);
            let ask = String::from_utf8_lossy(&buf[..n]).to_string();
            let Some(what) = ask.strip_prefix("j/").map(str::to_string) else {
                send_if_connected(&mut s, "ok");
                continue;
            };
            if what == "workspaces" {
                q.fetch_add(1, Ordering::SeqCst);
            }
            if what == "clients" {
                cq.fetch_add(1, Ordering::SeqCst);
            }
            let answer = st.lock().unwrap()[what.as_str()].to_string();
            send_if_connected(&mut s, &answer);
        }
    });
}

fn fake_hypr(run: &Path, sig: &str) -> FakeHypr {
    let dir = run.join("hypr").join(sig);
    std::fs::create_dir_all(&dir).unwrap();
    let state = Arc::new(Mutex::new(
        json!({"workspaces": [], "monitors": [], "activewindow": {}, "clients": []}),
    ));
    let queries = Arc::new(AtomicUsize::new(0));
    let clients_queries = Arc::new(AtomicUsize::new(0));
    answer_queries(
        UnixListener::bind(dir.join(".socket.sock")).unwrap(),
        Arc::clone(&state),
        Arc::clone(&queries),
        Arc::clone(&clients_queries),
    );
    let ev = UnixListener::bind(dir.join(".socket2.sock")).unwrap();
    let (tx, rx) = mpsc::channel::<String>();
    thread::spawn(move || {
        let mut conn: Option<UnixStream> = None;
        ev.set_nonblocking(true).unwrap();
        loop {
            if let Ok((s, _)) = ev.accept() {
                conn = Some(s);
            }
            match rx.recv_timeout(Duration::from_millis(10)) {
                Ok(text) if text == "CLOSE" => conn = None,
                Ok(text) => {
                    if conn.is_none() {
                        conn = ev.accept().ok().map(|(s, _)| s);
                    }
                    if let Some(c) = conn.as_mut() {
                        send_if_connected(c, &text);
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => return,
            }
        }
    });
    FakeHypr {
        state,
        queries,
        clients_queries,
        events: tx,
    }
}

fn ws(id: i64, windows: i64) -> Value {
    json!({"id": id, "name": id.to_string(), "monitor": "eDP-1", "windows": windows})
}

fn next_list_of(client: &mut Client, topic: &str, secs: u64) -> Msg {
    until(
        client,
        Duration::from_secs(secs),
        |msg| matches!(msg, FromCore::List { topic: changed, .. } if changed == topic),
    )
}

fn list_ops(msg: &Msg) -> &[ListOp] {
    let FromCore::List { ops, .. } = msg else {
        unreachable!("next_list_of gives list changes")
    };
    ops
}

#[test]
fn hypr_workspaces_follow_the_event_stream() {
    let run = scratch("hypr");
    let fake = fake_hypr(&run, "SIG");
    *fake.state.lock().unwrap() = json!({
        "workspaces": [ws(2, 1), ws(1, 0)],
        "monitors": [{"name": "eDP-1", "focused": true, "x": 0, "y": 0, "width": 2880, "height": 1800, "scale": 1.6, "activeWorkspace": {"id": 1}}],
        "activewindow": {},
    });
    let core = Core::start_with(
        &["--modules", "hypr"],
        &[
            ("XDG_RUNTIME_DIR", run.to_str().unwrap()),
            ("HYPRLAND_INSTANCE_SIGNATURE", "SIG"),
        ],
    );
    let mut client = core.client(Role::Ctl);
    eventually(Duration::from_secs(3), || {
        snap(&core.socket(), "hypr.workspaces")
            .as_array()
            .is_some_and(|workspaces| workspaces.len() == 2)
    });
    client
        .sub(&[
            "hypr.workspaces",
            "hypr.monitors",
            "hypr.active",
            "hypr.bar/eDP-1",
        ])
        .unwrap()
        .unwrap();
    let mut mirror = Mirror::new();
    while !mirror.ready("hypr.bar/eDP-1") || mirror.get("hypr.active").is_none() {
        mirror.apply(&next(&mut client, SHORT_WAIT)).unwrap();
    }
    bar_slots_start_as_hyprland_says(&mirror);
    a_new_workspace_is_one_insert_and_one_bar_update(&fake, &mut client, &mut mirror);
    a_burst_of_events_is_one_query(&fake, &mut client, &mut mirror);
    hyprland_coming_back_is_read_again(&fake, &mut client, &mut mirror);
    common::remove_dir_if_present(&run);
}

#[test]
fn hypr_clients_are_read_only_while_followed_and_once_per_burst() {
    let run = scratch("hypr-clients");
    let fake = fake_hypr(&run, "SIG");
    fake.state.lock().unwrap()["clients"] = json!([{"address": "0xa", "class": "code",
        "title": "proj", "pid": 7, "focusHistoryID": 0, "workspace": {"name": "1"}}]);
    let core = Core::start_with(
        &["--modules", "hypr"],
        &[
            ("XDG_RUNTIME_DIR", run.to_str().unwrap()),
            ("HYPRLAND_INSTANCE_SIGNATURE", "SIG"),
        ],
    );
    let clients_read = || fake.clients_queries.load(Ordering::SeqCst);
    eventually(Duration::from_secs(3), || {
        snap(&core.socket(), "hypr.workspaces").is_array()
    });
    let burst = "activewindow>>x,y\nwindowtitlev2>>a,b\nactivewindow>>x,y\n";
    fake.events.send(burst.into()).unwrap();
    thread::sleep(CLIENTS_SETTLED);
    assert_eq!(clients_read(), 0, "nobody follows hypr.clients");

    let mut client = core.client(Role::Ctl);
    client.sub(&["hypr.clients"]).unwrap().unwrap();
    let mut mirror = Mirror::new();
    while !mirror.ready("hypr.clients") || mirror.get("hypr.clients") == Some(&json!([])) {
        mirror.apply(&next(&mut client, SHORT_WAIT)).unwrap();
    }
    let row = &mirror.get("hypr.clients").unwrap()[0];
    assert_eq!(
        (&row["id"], &row["class"], &row["pid"]),
        (&json!("0xa"), &json!("code"), &json!(7))
    );
    assert_eq!(clients_read(), 1);

    for event in burst.split_inclusive('\n') {
        fake.events.send(event.into()).unwrap();
        thread::sleep(Duration::from_millis(40));
    }
    thread::sleep(CLIENTS_SETTLED);
    assert_eq!(
        clients_read(),
        2,
        "events apart within the settle are one read"
    );

    drop(client);
    thread::sleep(Duration::from_millis(100));
    fake.events.send(burst.into()).unwrap();
    thread::sleep(CLIENTS_SETTLED);
    assert_eq!(clients_read(), 2, "nobody follows hypr.clients again");
    common::remove_dir_if_present(&run);
}

fn bar_slots_start_as_hyprland_says(mirror: &Mirror) {
    let bar = mirror.get("hypr.bar/eDP-1").unwrap().clone();
    let slots: Vec<(String, bool, bool)> = bar
        .as_array()
        .unwrap()
        .iter()
        .map(|slot| {
            (
                slot["label"].as_str().unwrap().to_string(),
                slot["active"].as_bool().unwrap(),
                slot["empty"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        slots[..2],
        [
            ("\u{f405}".to_string(), true, true),
            ("1".to_string(), false, false)
        ]
    );
    assert_eq!(slots.len(), 5);
    assert_eq!(
        mirror.get("hypr.workspaces").unwrap()[0]["id"],
        "1",
        "in id order"
    );
    assert_eq!(mirror.get("hypr.monitors").unwrap()[0]["active_ws"], 1);
    assert_eq!(mirror.get("hypr.active").unwrap()["window"], Value::Null);
}

fn a_new_workspace_is_one_insert_and_one_bar_update(
    fake: &FakeHypr,
    client: &mut Client,
    mirror: &mut Mirror,
) {
    fake.state.lock().unwrap()["workspaces"] = json!([ws(1, 0), ws(2, 1), ws(3, 1)]);
    fake.events.send("createworkspacev2>>3,3\n".into()).unwrap();
    let msg = next_list_of(client, "hypr.workspaces", 3);
    let ops = list_ops(&msg);
    assert!(matches!(ops, [ListOp::Insert { at: 2, .. }]), "{ops:?}");
    mirror.apply(&msg).unwrap();
    let msg = next_list_of(client, "hypr.bar/eDP-1", 3);
    let ops = list_ops(&msg);
    assert!(matches!(ops, [ListOp::Update { at: 2, .. }]), "{ops:?}");
}

fn a_burst_of_events_is_one_query(fake: &FakeHypr, client: &mut Client, mirror: &mut Mirror) {
    thread::sleep(Duration::from_millis(100));
    let before = fake.queries.load(Ordering::SeqCst);
    fake.state.lock().unwrap()["workspaces"] = json!([ws(1, 2), ws(2, 1), ws(3, 1)]);
    fake.events
        .send(
            "openwindow>>a,1,x,y\nopenwindow>>b,1,x,y\nmovewindowv2>>a,1,1\nactivewindow>>x,y\n"
                .into(),
        )
        .unwrap();
    mirror
        .apply(&next_list_of(client, "hypr.workspaces", 3))
        .unwrap();
    thread::sleep(Duration::from_millis(100));
    assert_eq!(fake.queries.load(Ordering::SeqCst) - before, 1, "coalesced");
    assert_eq!(mirror.get("hypr.workspaces").unwrap()[0]["windows"], 2);
}

fn hyprland_coming_back_is_read_again(fake: &FakeHypr, client: &mut Client, mirror: &mut Mirror) {
    fake.events.send("CLOSE".into()).unwrap();
    thread::sleep(Duration::from_millis(100));
    fake.state.lock().unwrap()["workspaces"] = json!([ws(1, 2)]);
    mirror
        .apply(&next_list_of(client, "hypr.workspaces", 5))
        .unwrap();
    assert_eq!(
        mirror
            .get("hypr.workspaces")
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

fn send_if_connected(stream: &mut UnixStream, text: &str) {
    drop(stream.write_all(text.as_bytes()));
}
