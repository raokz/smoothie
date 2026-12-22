use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use super::super::Media;
use super::super::listening::RATE;
use super::super::wave::SILENT;
use super::*;
use crate::hub::Hub;
use crate::module::{Host, Module};
use crate::options::{Options, Profile};

const SOON: Duration = Duration::from_secs(10);
const LOOKS_EVERY: Duration = Duration::from_millis(5);
const HUM_SECONDS: usize = 3;

fn hub_and_ctx() -> (Hub, Ctx) {
    let opts = Options {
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
    };
    let hub = Hub::new(&opts);
    let media: Arc<dyn Module> = Arc::new(Media);
    hub.declare_module(&media);
    let host = Host {
        hub: hub.clone(),
        opts: Arc::new(opts),
    };
    let ctx = Ctx::new(
        "media",
        &host,
        hub.mailbox("media").expect("media's mailbox"),
    );
    (hub, ctx)
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "recorded audio is f32 samples"
)]
fn hum_file(test: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "smoothie-core-music-wallpaper-{test}-{}.f32",
        std::process::id()
    ));
    let hum: Vec<u8> = (0..HUM_SECONDS * RATE as usize)
        .map(|i| {
            (0.3 * (2.0 * std::f64::consts::PI * 80.0 * i as f64 / f64::from(RATE)).sin()) as f32
        })
        .flat_map(f32::to_le_bytes)
        .collect();
    fs::write(&path, hum).expect("the hum is written");
    path
}

#[tokio::test]
async fn a_recorder_that_ends_ends_the_listening() {
    let (_hub, ctx) = hub_and_ctx();
    let mut listening = Listening::start_with(child::helper("true"), &ctx).expect("started");
    tokio::time::timeout(SOON, listening.ended())
        .await
        .expect("the listening ended");
}

async fn thread_gone(publishing: &Arc<Mutex<bool>>) {
    let gone = async {
        while Arc::strong_count(publishing) > 1 {
            tokio::time::sleep(LOOKS_EVERY).await;
        }
    };
    tokio::time::timeout(SOON, gone)
        .await
        .expect("the thread ended");
}

fn bass(hub: &Hub) -> f64 {
    hub.get(WAVE_TOPIC)
        .and_then(|wave| wave[0].as_f64())
        .unwrap_or(0.0)
}

#[tokio::test]
async fn the_thread_ends_when_the_listening_is_dropped() {
    let (_hub, ctx) = hub_and_ctx();
    let mut recorder = child::helper("sleep");
    recorder.arg("60");
    let listening = Listening::start_with(recorder, &ctx).expect("started");
    let publishing = Arc::clone(&listening.publishing);
    drop(listening);
    thread_gone(&publishing).await;
}

#[tokio::test]
async fn what_it_hears_reaches_the_wave() {
    let (hub, ctx) = hub_and_ctx();
    let hum = hum_file("heard");
    let mut recorder = child::helper("cat");
    recorder.arg(&hum);
    let mut listening = Listening::start_with(recorder, &ctx).expect("started");
    tokio::time::timeout(SOON, listening.ended())
        .await
        .expect("the hum was heard");
    fs::remove_file(&hum).ok();
    assert!(bass(&hub) > 0.0, "the hum's bass reached the wave");
}

#[tokio::test]
async fn nothing_reaches_the_wave_once_dropped() {
    let (hub, ctx) = hub_and_ctx();
    let hum = hum_file("dropped");
    let mut recorder = child::helper("sh");
    recorder
        .args(["-c", "while cat \"$1\"; do :; done", "sh"])
        .arg(&hum);
    let listening = Listening::start_with(recorder, &ctx).expect("started");
    let publishing = Arc::clone(&listening.publishing);
    let heard = async {
        while bass(&hub) <= 0.0 {
            tokio::time::sleep(LOOKS_EVERY).await;
        }
    };
    tokio::time::timeout(SOON, heard)
        .await
        .expect("the hum was heard");
    drop(listening);
    ctx.val(WAVE_TOPIC, json!(SILENT));
    thread_gone(&publishing).await;
    fs::remove_file(&hum).ok();
    assert_eq!(hub.get(WAVE_TOPIC), Some(json!(SILENT)));
}
