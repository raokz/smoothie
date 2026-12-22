use futures_util::StreamExt;
use zbus::fdo::{DBusProxy, MonitoringProxy};
use zbus::message::Type as MessageType;
use zbus::names::BusName;
use zbus::{Connection, MatchRule, Message, MessageStream};

pub type Call = (&'static str, &'static str);

pub struct MethodCalls {
    stream: MessageStream,
    calls: Vec<Call>,
}

impl MethodCalls {
    pub async fn watch(calls: &[Call]) -> zbus::Result<MethodCalls> {
        let connection = zbus::connection::Builder::session()?.build().await?;
        let rules = calls
            .iter()
            .map(|(interface, member)| {
                Ok(MatchRule::builder()
                    .msg_type(MessageType::MethodCall)
                    .interface(*interface)?
                    .member(*member)?
                    .build())
            })
            .collect::<zbus::Result<Vec<MatchRule<'static>>>>()?;
        let stream = MessageStream::from(&connection);
        MonitoringProxy::new(&connection)
            .await?
            .become_monitor(&rules, 0)
            .await?;
        Ok(MethodCalls {
            stream,
            calls: calls.to_vec(),
        })
    }

    pub async fn next(&mut self) -> Option<Message> {
        loop {
            let Ok(message) = self.stream.next().await? else {
                continue;
            };
            if is_one_of(&message, &self.calls) {
                return Some(message);
            }
        }
    }
}

fn is_one_of(message: &Message, calls: &[Call]) -> bool {
    let header = message.header();
    if header.message_type() != MessageType::MethodCall {
        return false;
    }
    let (Some(interface), Some(member)) = (header.interface(), header.member()) else {
        return false;
    };
    calls
        .iter()
        .any(|call| *call == (interface.as_str(), member.as_str()))
}

pub async fn sender_pid(bus: &Connection, sender: &str) -> Option<u32> {
    let name = BusName::try_from(sender).ok()?;
    DBusProxy::new(bus)
        .await
        .ok()?
        .get_connection_unix_process_id(name)
        .await
        .ok()
}
