use std::collections::HashMap;
use std::io;
use std::io::ErrorKind;

use futures_util::StreamExt;
use zbus::MatchRule;
use zbus::Message;
use zbus::MessageStream;
use zbus::message::Type as MessageType;
use zbus::zvariant::Value;

use crate::util::objmgr;

const LOGIND: &str = "org.freedesktop.login1";
const LOGIND_PATH: &str = "/org/freedesktop/login1";
const LOGIND_MANAGER: &str = "org.freedesktop.login1.Manager";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const LID_CLOSED: &str = "LidClosed";
const QUEUED_SIGNALS: usize = 16;

pub(super) struct LidSwitch {
    signals: MessageStream,
}

impl LidSwitch {
    pub(super) async fn follow() -> Option<LidSwitch> {
        match manager_changes().await {
            Ok(signals) => Some(LidSwitch { signals }),
            Err(error) => {
                log::info!("fingerprint: not following the lid: {error}");
                None
            }
        }
    }

    pub(super) async fn shut_changed(&mut self) -> io::Result<bool> {
        loop {
            let signal = self
                .signals
                .next()
                .await
                .ok_or_else(|| io::Error::new(ErrorKind::UnexpectedEof, "the system bus hung up"))?
                .map_err(io::Error::other)?;
            if let Some(shut) = lid_shut(&signal) {
                return Ok(shut);
            }
        }
    }
}

async fn manager_changes() -> zbus::Result<MessageStream> {
    let connection = objmgr::system_bus().await?;
    let rule = MatchRule::builder()
        .msg_type(MessageType::Signal)
        .sender(LOGIND)?
        .path(LOGIND_PATH)?
        .interface(PROPERTIES)?
        .member("PropertiesChanged")?
        .arg(0, LOGIND_MANAGER)?
        .build();
    MessageStream::for_match_rule(rule, &connection, Some(QUEUED_SIGNALS)).await
}

fn lid_shut(signal: &Message) -> Option<bool> {
    let body = signal.body();
    let (_, changed, _) = body
        .deserialize::<(&str, HashMap<&str, Value<'_>>, Vec<&str>)>()
        .ok()?;
    changed.get(LID_CLOSED)?.downcast_ref().ok()
}
