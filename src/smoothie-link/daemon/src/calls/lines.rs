use std::collections::HashMap;
use std::time::Duration;

use tokio::time;
use zbus::Connection;
use zbus::fdo::ObjectManagerProxy;
use zbus::zvariant::OwnedValue;

pub(super) const TELEPHONY: &str = "org.pipewire.Telephony";
pub(super) const TELEPHONY_PATH: &str = "/org/pipewire/Telephony";
pub(super) const GATEWAY: &str = "org.pipewire.Telephony.AudioGateway1";
pub(super) const TRANSPORT: &str = "org.pipewire.Telephony.AudioGatewayTransport1";
pub(super) const CALL: &str = "org.pipewire.Telephony.Call1";
const LIST_LIMIT: Duration = Duration::from_secs(3);
const INCOMING: &str = "incoming";
const WAITING: &str = "waiting";
const ACTIVE: &str = "active";
const HELD: &str = "held";
const DIALING: &str = "dialing";
const ALERTING: &str = "alerting";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Part {
    pub(super) path: String,
    pub(super) address: Option<String>,
    pub(super) call: Option<Line>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Line {
    pub(super) state: String,
    pub(super) number: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Found {
    pub(crate) gateway: String,
    pub(crate) call: String,
    pub(crate) waiting: bool,
}

pub(super) async fn listed(bus: &Connection) -> zbus::Result<Vec<Part>> {
    time::timeout(LIST_LIMIT, listed_all(bus))
        .await
        .map_err(|_| zbus::Error::Failure("listing the hands-free calls took too long".into()))?
}

async fn listed_all(bus: &Connection) -> zbus::Result<Vec<Part>> {
    let mut parts = parts_of(managed(bus, TELEPHONY_PATH).await?);
    let gateways: Vec<String> = parts
        .iter()
        .filter(|part| part.address.is_some())
        .map(|part| part.path.clone())
        .collect();
    for gateway in gateways {
        let objects = managed(bus, &gateway).await?;
        parts.extend(
            parts_of(objects)
                .into_iter()
                .filter(|part| part.call.is_some()),
        );
    }
    Ok(parts)
}

type Managed = HashMap<
    zbus::zvariant::OwnedObjectPath,
    HashMap<zbus::names::OwnedInterfaceName, HashMap<String, OwnedValue>>,
>;

async fn managed(bus: &Connection, path: &str) -> zbus::Result<Managed> {
    ObjectManagerProxy::builder(bus)
        .destination(TELEPHONY)?
        .path(path.to_owned())?
        .build()
        .await?
        .get_managed_objects()
        .await
        .map_err(zbus::Error::from)
}

fn parts_of(objects: Managed) -> Vec<Part> {
    objects
        .into_iter()
        .map(|(path, interfaces)| {
            let interfaces: HashMap<String, HashMap<String, OwnedValue>> = interfaces
                .into_iter()
                .map(|(name, properties)| (name.to_string(), properties))
                .collect();
            Part {
                path: path.to_string(),
                address: interfaces
                    .get(GATEWAY)
                    .and_then(|properties| text(properties, "Address")),
                call: interfaces.get(CALL).map(|properties| Line {
                    state: text(properties, "State").unwrap_or_default(),
                    number: text(properties, "LineIdentification").unwrap_or_default(),
                }),
            }
        })
        .collect()
}

fn text(properties: &HashMap<String, OwnedValue>, name: &str) -> Option<String> {
    properties
        .get(name)
        .and_then(|value| String::try_from(value.try_clone().ok()?).ok())
}

pub(super) fn has_gateway(parts: &[Part], address: &str) -> bool {
    gateway_of(parts, address).is_some()
}

struct Listed<'a> {
    gateway: &'a str,
    path: &'a str,
    line: &'a Line,
}

impl Listed<'_> {
    fn found(&self) -> Found {
        Found {
            gateway: self.gateway.to_owned(),
            call: self.path.to_owned(),
            waiting: self.line.state == WAITING,
        }
    }

    fn rings(&self) -> bool {
        self.line.state == INCOMING || self.line.state == WAITING
    }

    fn answered(&self) -> bool {
        self.line.state == ACTIVE || self.line.state == HELD
    }

    fn live(&self) -> bool {
        self.answered() || self.line.state == DIALING || self.line.state == ALERTING
    }
}

fn calls_of<'a>(parts: &'a [Part], address: &'a str) -> impl Iterator<Item = Listed<'a>> {
    parts
        .iter()
        .filter(move |gateway| {
            gateway
                .address
                .as_deref()
                .is_some_and(|its| its.eq_ignore_ascii_case(address))
        })
        .flat_map(move |gateway| {
            parts.iter().filter_map(move |part| {
                let line = part.call.as_ref()?;
                part.path
                    .strip_prefix(gateway.path.as_str())
                    .is_some_and(|rest| rest.starts_with('/'))
                    .then_some(Listed {
                        gateway: &gateway.path,
                        path: &part.path,
                        line,
                    })
            })
        })
}

pub(super) fn any_call(parts: &[Part], address: &str) -> bool {
    calls_of(parts, address).next().is_some()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Wanted<'a> {
    pub(super) ringing: bool,
    pub(super) number: &'a str,
    pub(super) alone: bool,
}

impl Wanted<'_> {
    pub(super) fn find(self, parts: &[Part], address: &str) -> Option<Found> {
        let calls: Vec<Listed> = calls_of(parts, address)
            .filter(|call| {
                if self.ringing {
                    call.rings()
                } else {
                    call.live()
                }
            })
            .collect();
        let the_active = || {
            let fits = |call: &Listed| self.unnamed(call) && call.line.state == ACTIVE;
            one(&calls, fits).filter(|_| self.alone && !self.ringing)
        };
        self.among(&calls).or_else(the_active).map(Listed::found)
    }

    pub(super) fn answered_since(self, parts: &[Part], address: &str) -> Option<Found> {
        if !self.ringing {
            return None;
        }
        let answered: Vec<Listed> = calls_of(parts, address).filter(Listed::answered).collect();
        self.among(&answered).map(Listed::found)
    }

    fn among<'a, 'p>(self, calls: &'a [Listed<'p>]) -> Option<&'a Listed<'p>> {
        one(calls, |call| same_number(&call.line.number, self.number))
            .or_else(|| one(calls, |call| self.unnamed(call)).filter(|_| self.alone))
    }

    fn unnamed(self, call: &Listed) -> bool {
        digits(&call.line.number).is_empty() || digits(self.number).is_empty()
    }
}

fn one<'a, 'p>(calls: &'a [Listed<'p>], fits: impl Fn(&Listed) -> bool) -> Option<&'a Listed<'p>> {
    let mut fitting = calls.iter().filter(|call| fits(call));
    fitting.next().filter(|_| fitting.next().is_none())
}

pub(super) fn gateway_of(parts: &[Part], address: &str) -> Option<String> {
    parts
        .iter()
        .find(|part| {
            part.address
                .as_deref()
                .is_some_and(|its| its.eq_ignore_ascii_case(address))
        })
        .map(|part| part.path.clone())
}

fn digits(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

fn same_number(left: &str, right: &str) -> bool {
    let (left, right) = (digits(left), digits(right));
    !left.is_empty() && !right.is_empty() && (left.ends_with(&right) || right.ends_with(&left))
}

#[cfg(test)]
mod tests;
