use std::io;
use std::path::Path;
use std::time::Duration;

use serde_json::Value;
use tokio::io::AsyncReadExt;
use tokio::io::AsyncWriteExt;
use tokio::net::UnixStream;
use tokio::time;

use crate::firmware::device::Kind;
use crate::firmware::shown::FwupdState;

const LIVE_LAYER: &str = "/usr/lib/smoothie-live";
const SECURE_BOOT_SOCKET: &str = "/run/smoothie/secureboot.sock";
const STATUS: &[u8] = b"status\n";
const TOLD: &str = "ok ";
const NOT_ENROLLED: &str = "no";
const ASK_WITHIN: Duration = Duration::from_secs(20);

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Machine {
    pub(super) smoothie_keys: bool,
}

#[must_use]
pub(super) fn is_live_session() -> bool {
    Path::new(LIVE_LAYER).is_dir()
}

impl Machine {
    pub(super) async fn read(state: &FwupdState) -> Machine {
        let smoothie_keys = state.offers(Kind::OwnerKey) && own_keys_enrolled().await;
        Machine { smoothie_keys }
    }
}

async fn own_keys_enrolled() -> bool {
    let status = match time::timeout(ASK_WITHIN, secure_boot_status()).await {
        Ok(Ok(status)) => status,
        Ok(Err(error)) => {
            log::info!("asking whether Smoothie's Secure Boot keys are in: {error}");
            return false;
        }
        Err(_) => {
            log::info!("Secure Boot's status didn't come within {ASK_WITHIN:?}");
            return false;
        }
    };
    let enrolled = enrolled_in(&status);
    if enrolled.is_none() {
        log::info!(
            "Secure Boot's status said nothing of its keys: {}",
            status.trim()
        );
    }
    enrolled.is_some_and(|enrolled| enrolled != NOT_ENROLLED)
}

fn enrolled_in(status: &str) -> Option<String> {
    let told: Value = serde_json::from_str(status.trim().strip_prefix(TOLD)?).ok()?;
    told.get("enrolled")?.as_str().map(String::from)
}

async fn secure_boot_status() -> io::Result<String> {
    let mut socket = UnixStream::connect(SECURE_BOOT_SOCKET).await?;
    socket.write_all(STATUS).await?;
    socket.shutdown().await?;
    let mut status = String::new();
    socket.read_to_string(&mut status).await?;
    Ok(status)
}
