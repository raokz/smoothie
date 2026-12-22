use std::collections::HashMap;
use std::time::Duration;

use futures_lite::StreamExt;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time;
use tokio::time::Instant;
use zbus::Connection;
use zbus::MatchRule;
use zbus::MessageStream;
use zbus::message::Type;
use zbus::zvariant::OwnedObjectPath;
use zbus::zvariant::OwnedValue;

use super::Event;
use super::lines::Found;
use super::lines::TELEPHONY;
use super::lines::listed;
use super::transport;
use super::transport::Sound;

const SOUND_GRACE: Duration = Duration::from_secs(3);
const BACKOFF_FIRST: Duration = Duration::from_secs(1);
const BACKOFF_MOST: Duration = Duration::from_secs(30);
const NEVER: Duration = Duration::from_hours(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum End {
    Over,
    Lost,
    SoundMoved,
}

pub(super) fn watch(
    bus: Connection,
    found: Found,
    generation: u64,
    events: mpsc::UnboundedSender<Event>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut wait = BACKOFF_FIRST;
        let end = loop {
            match until_over(&bus, &found).await {
                Ok(end) => break end,
                Err(error) => {
                    log::warn!("the hands-free call can't be watched, trying again: {error}");
                    time::sleep(wait).await;
                    wait = (wait * 2).min(BACKOFF_MOST);
                }
            }
        };
        events.send(Event::HereEnded(generation, end)).ok();
    })
}

struct Signals {
    owners: MessageStream,
    removed: MessageStream,
    changes: MessageStream,
    states: MessageStream,
}

async fn until_over(bus: &Connection, found: &Found) -> zbus::Result<End> {
    let mut signals = signals(bus, found).await?;
    let parts = listed(bus).await?;
    if !parts.iter().any(|part| part.path == found.call) {
        return Ok(End::Over);
    }
    let mut quiet = transport::state(bus, &found.gateway)
        .await
        .filter(|word| Sound::of(word) == Sound::Out)
        .map(|_| Instant::now());
    loop {
        let due = quiet.map_or_else(|| Instant::now() + NEVER, |at| at + SOUND_GRACE);
        tokio::select! {
            Some(_) = signals.owners.next() => return Ok(End::Lost),
            Some(Ok(message)) = signals.removed.next() => {
                let gone = message
                    .body()
                    .deserialize::<(OwnedObjectPath, Vec<String>)>()
                    .ok()
                    .map(|(path, _)| path);
                match gone.as_ref().map(|path| path.as_str()) {
                    Some(path) if path == found.call => return Ok(End::Over),
                    Some(path) if path == found.gateway => return Ok(End::Lost),
                    _ => {}
                }
            }
            Some(Ok(message)) = signals.changes.next() => {
                let over = message
                    .body()
                    .deserialize::<(String, HashMap<String, OwnedValue>, Vec<String>)>()
                    .is_ok_and(|(_, properties, _)| is_over(&properties));
                if over {
                    return Ok(End::Over);
                }
            }
            Some(Ok(message)) = signals.states.next() => {
                if let Some(word) = transport::state_in(&message) {
                    quiet = match Sound::of(&word) {
                        Sound::Out => quiet.or_else(|| Some(Instant::now())),
                        _ => None,
                    };
                }
            }
            () = time::sleep_until(due), if quiet.is_some() => return Ok(End::SoundMoved),
            else => return Err(zbus::Error::Failure("the call's signals ended".into())),
        }
    }
}

async fn signals(bus: &Connection, found: &Found) -> zbus::Result<Signals> {
    let owners = MessageStream::for_match_rule(
        MatchRule::builder()
            .msg_type(Type::Signal)
            .sender("org.freedesktop.DBus")?
            .interface("org.freedesktop.DBus")?
            .member("NameOwnerChanged")?
            .arg(0, TELEPHONY)?
            .build(),
        bus,
        None,
    )
    .await?;
    let removed = MessageStream::for_match_rule(
        MatchRule::builder()
            .msg_type(Type::Signal)
            .sender(TELEPHONY)?
            .interface("org.freedesktop.DBus.ObjectManager")?
            .member("InterfacesRemoved")?
            .build(),
        bus,
        None,
    )
    .await?;
    let changes = MessageStream::for_match_rule(
        MatchRule::builder()
            .msg_type(Type::Signal)
            .sender(TELEPHONY)?
            .path(found.call.as_str())?
            .interface("org.freedesktop.DBus.Properties")?
            .member("PropertiesChanged")?
            .build(),
        bus,
        None,
    )
    .await?;
    let states = transport::states(bus, &found.gateway).await?;
    Ok(Signals {
        owners,
        removed,
        changes,
        states,
    })
}

fn is_over(properties: &HashMap<String, OwnedValue>) -> bool {
    properties
        .get("State")
        .and_then(|value| String::try_from(value.try_clone().ok()?).ok())
        .is_some_and(|state| state == "disconnected")
}

#[cfg(test)]
mod tests {
    use zbus::zvariant::Value;

    use super::*;

    fn state(word: &str) -> HashMap<String, OwnedValue> {
        HashMap::from([(
            "State".to_owned(),
            OwnedValue::try_from(Value::from(word)).expect("value"),
        )])
    }

    #[test]
    fn a_call_is_over_when_it_reads_disconnected() {
        assert!(is_over(&state("disconnected")));
        assert!(!is_over(&state("active")));
        assert!(!is_over(&HashMap::new()));
    }
}
