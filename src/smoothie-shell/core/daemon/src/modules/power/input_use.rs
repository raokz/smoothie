use std::convert::Infallible;
use std::future;
use std::io;
use std::io::ErrorKind;
use std::mem;
use std::time::Duration;

use tokio::sync::watch;
use tokio::task;
use tokio::task::JoinHandle;
use tokio::time;

use crate::util::wayland;
use crate::util::wayland::Connection;
use crate::util::wayland::Interface;

const FOLLOW_AGAIN_AFTER: Duration = Duration::from_secs(5);
const ASK_AGAIN_AFTER: Duration = Duration::from_mins(5);

const SEAT_INTERFACE: Interface = Interface {
    name: "wl_seat",
    version: 1,
};
const IDLE_NOTIFIER_INTERFACE: Interface = Interface {
    name: "ext_idle_notifier_v1",
    version: 2,
};

const SEAT: u32 = wayland::FIRST_FREE_OBJECT;
const IDLE_NOTIFIER: u32 = SEAT + 1;
const NOTIFICATION: u32 = SEAT + 2;

const GET_INPUT_IDLE_NOTIFICATION: u16 = 2;

const NOTIFICATION_IDLED: u16 = 0;
const NOTIFICATION_RESUMED: u16 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum InputUse {
    InUse,
    Resting,
}

pub(super) struct InputUseWatch {
    news: watch::Receiver<InputUse>,
    task: JoinHandle<()>,
}

impl InputUseWatch {
    pub(super) fn start(rests_after: Duration) -> InputUseWatch {
        let (tell, news) = watch::channel(InputUse::Resting);
        InputUseWatch {
            news,
            task: task::spawn(follow(tell, rests_after)),
        }
    }

    pub(super) async fn changed(&mut self) -> InputUse {
        if self.news.changed().await.is_err() {
            return future::pending().await;
        }
        *self.news.borrow_and_update()
    }
}

impl Drop for InputUseWatch {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn follow(tell: watch::Sender<InputUse>, rests_after: Duration) {
    loop {
        let Err(error) = follow_compositor(&tell, rests_after).await;
        change(&tell, InputUse::Resting);
        if wayland::socket().is_none() {
            log::info!("power: no Wayland display: only the touchpad starts the input boost");
            return;
        }
        log::warn!("power: the compositor's input idle signal: {error}");
        time::sleep(if error.kind() == ErrorKind::Unsupported {
            ASK_AGAIN_AFTER
        } else {
            FOLLOW_AGAIN_AFTER
        })
        .await;
    }
}

async fn follow_compositor(
    tell: &watch::Sender<InputUse>,
    rests_after: Duration,
) -> io::Result<Infallible> {
    let mut connection = Connection::open().await?;
    connection.bind(SEAT_INTERFACE, SEAT).await?;
    connection
        .bind(IDLE_NOTIFIER_INTERFACE, IDLE_NOTIFIER)
        .await?;
    let timeout_ms =
        u32::try_from(rests_after.as_millis()).expect("the boost holds for a second or two");
    connection
        .request(
            IDLE_NOTIFIER,
            GET_INPUT_IDLE_NOTIFICATION,
            &[NOTIFICATION, timeout_ms, SEAT],
        )
        .await?;
    change(tell, InputUse::InUse);
    loop {
        let event = connection.next_event().await?;
        match (event.object, event.opcode) {
            (NOTIFICATION, NOTIFICATION_IDLED) => change(tell, InputUse::Resting),
            (NOTIFICATION, NOTIFICATION_RESUMED) => change(tell, InputUse::InUse),
            _ => {}
        }
    }
}

fn change(tell: &watch::Sender<InputUse>, now: InputUse) {
    tell.send_if_modified(|last| mem::replace(last, now) != now);
}
