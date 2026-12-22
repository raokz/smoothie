use std::collections::HashMap;
use std::future::Future;
use std::time::Duration;

use futures_lite::StreamExt;
use tokio::time;
use tokio::time::Instant;
use zbus::Connection;
use zbus::MatchRule;
use zbus::MessageStream;
use zbus::message::Type;
use zbus::zvariant::OwnedValue;
use zbus::zvariant::Value;

use super::lines::CALL;
use super::lines::TELEPHONY;
use super::lines::TELEPHONY_PATH;
use super::lines::TRANSPORT;

pub(super) const CALL_LIMIT: Duration = Duration::from_secs(3);
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const ACTIVATE_LIMIT: Duration = Duration::from_secs(2);
const PENDING_LIMIT: Duration = Duration::from_secs(6);

pub(super) async fn bounded<T>(
    what: &str,
    call: impl Future<Output = zbus::Result<T>>,
) -> Result<T, String> {
    match time::timeout(CALL_LIMIT, call).await {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(error)) => Err(format!("{what} failed: {error}")),
        Err(_) => Err(format!("{what} took too long")),
    }
}

pub(super) async fn call_of(bus: &Connection, call: &str, method: &str) -> Result<(), String> {
    bounded(
        method,
        bus.call_method(Some(TELEPHONY), call, Some(CALL), method, &()),
    )
    .await
    .map(|_| ())
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Answered {
    Yes,
    NotRinging,
    Unknown(String),
}

fn not_ringing(name: &str) -> bool {
    name.ends_with("Error.InvalidState")
}

pub(super) async fn answer(bus: &Connection, call: &str) -> Answered {
    let asked = bus.call_method(Some(TELEPHONY), call, Some(CALL), "Answer", &());
    match time::timeout(CALL_LIMIT, asked).await {
        Ok(Ok(_)) => Answered::Yes,
        Ok(Err(zbus::Error::MethodError(name, _, _))) if not_ringing(name.as_str()) => {
            Answered::NotRinging
        }
        Ok(Err(error)) => Answered::Unknown(format!("Answer failed: {error}")),
        Err(_) => Answered::Unknown("Answer took too long".to_owned()),
    }
}

fn activation_refused(name: &str) -> bool {
    name.ends_with("Error.InvalidState") || name.ends_with("Error.NotSupported")
}

pub(super) async fn activate(bus: &Connection, gateway: &str) -> Result<(), String> {
    let call = bus.call_method(Some(TELEPHONY), gateway, Some(TRANSPORT), "Activate", &());
    match time::timeout(ACTIVATE_LIMIT, call).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(zbus::Error::MethodError(name, _, _))) if activation_refused(name.as_str()) => {
            log::debug!("the call sound was not activated: {name}");
            Ok(())
        }
        Ok(Err(error)) => Err(format!("activating the call sound failed: {error}")),
        Err(_) => Err("activating the call sound took too long".to_owned()),
    }
}

pub(super) async fn set_reject(bus: &Connection, gateway: &str, on: bool) -> Result<(), String> {
    bounded(
        "setting the call sound refusal",
        bus.call_method(
            Some(TELEPHONY),
            gateway,
            Some(PROPERTIES),
            "Set",
            &(TRANSPORT, "RejectSCO", Value::from(on)),
        ),
    )
    .await
    .map(|_| ())
}

pub(super) async fn states(bus: &Connection, gateway: &str) -> zbus::Result<MessageStream> {
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender(TELEPHONY)?
        .path(gateway)?
        .interface(PROPERTIES)?
        .member("PropertiesChanged")?
        .build();
    MessageStream::for_match_rule(rule, bus, None).await
}

pub(super) struct Listing {
    added: MessageStream,
    changed: MessageStream,
}

impl Listing {
    pub(super) async fn watch(bus: &Connection) -> zbus::Result<Self> {
        let added = MatchRule::builder()
            .msg_type(Type::Signal)
            .sender(TELEPHONY)?
            .path_namespace(TELEPHONY_PATH)?
            .interface("org.freedesktop.DBus.ObjectManager")?
            .member("InterfacesAdded")?
            .build();
        let changed = MatchRule::builder()
            .msg_type(Type::Signal)
            .sender(TELEPHONY)?
            .path_namespace(TELEPHONY_PATH)?
            .interface(PROPERTIES)?
            .member("PropertiesChanged")?
            .arg(0, CALL)?
            .build();
        Ok(Self {
            added: MessageStream::for_match_rule(added, bus, None).await?,
            changed: MessageStream::for_match_rule(changed, bus, None).await?,
        })
    }

    pub(super) async fn changes(&mut self) -> bool {
        tokio::select! {
            Some(_) = self.added.next() => true,
            Some(_) = self.changed.next() => true,
            else => false,
        }
    }
}

async fn property(bus: &Connection, path: &str, interface: &str, name: &str) -> Option<OwnedValue> {
    let reply = bounded(
        "reading a call property",
        bus.call_method(
            Some(TELEPHONY),
            path,
            Some(PROPERTIES),
            "Get",
            &(interface, name),
        ),
    )
    .await
    .inspect_err(|error| log::debug!("{error}"))
    .ok()?;
    reply.body().deserialize().ok()
}

pub(super) async fn call_state(bus: &Connection, call: &str) -> Option<String> {
    let value = property(bus, call, CALL, "State").await?;
    String::try_from(value).ok()
}

pub(super) async fn rejects_sound(bus: &Connection, gateway: &str) -> Option<bool> {
    let value = property(bus, gateway, TRANSPORT, "RejectSCO").await?;
    bool::try_from(value).ok()
}

pub(super) async fn state(bus: &Connection, gateway: &str) -> Option<String> {
    let value = property(bus, gateway, TRANSPORT, "State").await?;
    String::try_from(value).ok()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Sound {
    Out,
    Pending,
    Active,
}

impl Sound {
    pub(super) fn of(state: &str) -> Self {
        match state {
            "active" => Self::Active,
            "pending" => Self::Pending,
            _ => Self::Out,
        }
    }
}

pub(super) fn state_word(
    interface: &str,
    properties: &HashMap<String, OwnedValue>,
) -> Option<String> {
    if interface != TRANSPORT {
        return None;
    }
    properties
        .get("State")
        .and_then(|value| String::try_from(value.try_clone().ok()?).ok())
}

pub(super) fn state_in(message: &zbus::Message) -> Option<String> {
    let (interface, properties, _) = message
        .body()
        .deserialize::<(String, HashMap<String, OwnedValue>, Vec<String>)>()
        .ok()?;
    state_word(&interface, &properties)
}

pub(super) async fn sound_arrives(
    bus: &Connection,
    states: &mut MessageStream,
    gateway: &str,
    limit: Duration,
    need: Sound,
) -> Sound {
    let mut seen = state(bus, gateway)
        .await
        .map_or(Sound::Out, |word| Sound::of(&word));
    if seen >= need {
        return seen;
    }
    let mut deadline = Instant::now()
        + if seen == Sound::Pending {
            PENDING_LIMIT
        } else {
            limit
        };
    while let Ok(Some(Ok(message))) = time::timeout_at(deadline, states.next()).await {
        match state_in(&message).map_or(Sound::Out, |word| Sound::of(&word)) {
            Sound::Active => return Sound::Active,
            Sound::Pending if need == Sound::Pending => return Sound::Pending,
            Sound::Pending if seen != Sound::Pending => {
                seen = Sound::Pending;
                deadline = deadline.max(Instant::now() + PENDING_LIMIT);
            }
            _ => {}
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state_of(word: &str) -> HashMap<String, OwnedValue> {
        HashMap::from([(
            "State".to_owned(),
            OwnedValue::try_from(Value::from(word)).expect("value"),
        )])
    }

    #[test]
    fn pending_and_active_are_the_sound_coming_anything_else_is_not() {
        assert_eq!(Sound::of("active"), Sound::Active);
        assert_eq!(Sound::of("pending"), Sound::Pending);
        assert_eq!(Sound::of("idle"), Sound::Out);
        assert_eq!(Sound::of("error"), Sound::Out);
        assert!(Sound::Active > Sound::Pending && Sound::Pending > Sound::Out);
    }

    #[test]
    fn only_the_transports_state_is_read() {
        assert_eq!(
            state_word(TRANSPORT, &state_of("pending")).as_deref(),
            Some("pending")
        );
        assert_eq!(state_word(CALL, &state_of("active")), None);
        assert_eq!(state_word(TRANSPORT, &HashMap::new()), None);
    }

    #[test]
    fn an_answer_refused_for_its_state_means_the_call_no_longer_rings() {
        assert!(not_ringing("org.pipewire.Telephony.Error.InvalidState"));
        assert!(!not_ringing("org.pipewire.Telephony.Error.Failed"));
        assert!(!not_ringing("org.pipewire.Telephony.Error.CME"));
    }

    #[test]
    fn only_a_wrong_state_or_a_missing_codec_is_a_refused_activation() {
        assert!(activation_refused(
            "org.pipewire.Telephony.Error.InvalidState"
        ));
        assert!(activation_refused(
            "org.pipewire.Telephony.Error.NotSupported"
        ));
        assert!(!activation_refused("org.pipewire.Telephony.Error.Failed"));
    }
}
