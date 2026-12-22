use std::io;

use crate::util::wayland;
use crate::util::wayland::Connection;
use crate::util::wayland::Interface;

const NOTIFIER_INTERFACE: Interface = Interface {
    name: "hyprland_lock_notifier_v1",
    version: 1,
};

const NOTIFIER: u32 = wayland::FIRST_FREE_OBJECT;
const NOTIFICATION: u32 = NOTIFIER + 1;

const NOTIFIER_GET_LOCK_NOTIFICATION: u16 = 1;

const NOTIFICATION_LOCKED: u16 = 0;
const NOTIFICATION_UNLOCKED: u16 = 1;

pub(super) async fn follow(mut report_locked: impl FnMut(bool)) -> io::Result<()> {
    let mut connection = Connection::open().await?;
    connection.bind(NOTIFIER_INTERFACE, NOTIFIER).await?;
    connection
        .request(NOTIFIER, NOTIFIER_GET_LOCK_NOTIFICATION, &[NOTIFICATION])
        .await?;
    loop {
        let event = connection.next_event().await?;
        match (event.object, event.opcode) {
            (NOTIFICATION, NOTIFICATION_LOCKED) => report_locked(true),
            (NOTIFICATION, NOTIFICATION_UNLOCKED) => report_locked(false),
            _ => {}
        }
    }
}
