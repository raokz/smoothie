use std::collections::HashMap;
use std::pin::pin;

use futures_util::StreamExt;
use zbus::Connection;
use zbus::MatchRule;
use zbus::Message;
use zbus::MessageStream;
use zbus::Proxy;
use zbus::message::Type as MessageType;
use zbus::proxy::MethodFlags;
use zbus::zvariant::Fd;
use zbus::zvariant::OwnedValue;
use zbus::zvariant::Value;

use crate::firmware::bus;
use crate::firmware::bus::ReadError;
use crate::firmware::device::Device;
use crate::firmware::device::Restart;
use crate::firmware::fields::Fields;
use crate::firmware::install::download::SealedRelease;
use crate::firmware::install::status::FwupdStatus;
use crate::firmware::install::status::Heard;
use crate::firmware::release::Release;

const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const PROPERTIES_CHANGED: &str = "PropertiesChanged";
const STATUS: &str = "Status";
const PERCENTAGE: &str = "Percentage";
const BATTERY_THRESHOLD: &str = "BatteryThreshold";
const QUEUED_CHANGES: usize = 64;

type ChangedProperties = (String, HashMap<String, OwnedValue>, Vec<String>);

pub(super) struct FwupdSession {
    connection: Connection,
    fwupd: Proxy<'static>,
}

impl FwupdSession {
    pub(super) async fn opened() -> Result<FwupdSession, ReadError> {
        bus::answered_in_time(async {
            let connection = Connection::system().await?;
            let fwupd = bus::fwupd_proxy(&connection).await?;
            fwupd
                .call::<_, _, ()>("SetFeatureFlags", &(bus::FEATURE_FLAGS,))
                .await?;
            Ok::<FwupdSession, zbus::Error>(FwupdSession { connection, fwupd })
        })
        .await
    }

    pub(super) async fn battery_threshold(&self) -> Option<i64> {
        let asked = self
            .fwupd
            .call::<_, _, HashMap<String, String>>("GetReportMetadata", &());
        let metadata = bus::answered_in_time(asked)
            .await
            .inspect_err(|error| log::info!("fwupd's report metadata: {error}"))
            .ok()?;
        metadata.get(BATTERY_THRESHOLD)?.parse().ok()
    }

    pub(super) async fn offered_release(
        &self,
        device_id: &str,
    ) -> Result<Option<Release>, ReadError> {
        bus::answered_in_time(bus::offered_release(&self.fwupd, device_id)).await
    }

    pub(super) async fn restart_now(&self, device_id: &str) -> Result<Option<Restart>, ReadError> {
        bus::answered_in_time(async {
            let records = self
                .fwupd
                .call::<_, _, Vec<HashMap<String, OwnedValue>>>("GetDevices", &())
                .await?;
            Ok::<_, zbus::Error>(
                records
                    .into_iter()
                    .map(Fields::from)
                    .filter_map(|fields| Device::from_fields(&fields))
                    .find(|device| device.id == device_id)
                    .map(|device| device.restart()),
            )
        })
        .await
    }

    pub(super) async fn installed(
        &self,
        device_id: &str,
        release: &SealedRelease,
        mut heard: impl FnMut(Heard),
    ) -> zbus::Result<()> {
        let rule = MatchRule::builder()
            .msg_type(MessageType::Signal)
            .sender(bus::SERVICE)?
            .path(bus::PATH)?
            .interface(PROPERTIES)?
            .member(PROPERTIES_CHANGED)?
            .build();
        let mut changes =
            MessageStream::for_match_rule(rule, &self.connection, Some(QUEUED_CHANGES)).await?;
        let no_options: HashMap<&str, Value<'_>> = HashMap::new();
        let arguments = (device_id, Fd::from(release.as_file()), no_options);
        let install = self.fwupd.call_with_flags::<_, _, ()>(
            "Install",
            MethodFlags::AllowInteractiveAuth.into(),
            &arguments,
        );
        let mut install = pin!(install);
        loop {
            tokio::select! {
                answer = &mut install => return answer.map(drop),
                Some(change) = changes.next() => {
                    for told in told_changes(change) {
                        heard(told);
                    }
                }
            }
        }
    }
}

pub(super) fn told_changes(change: zbus::Result<Message>) -> Vec<Heard> {
    let changed: ChangedProperties = match change.and_then(|message| message.body().deserialize()) {
        Ok(changed) => changed,
        Err(error) => {
            log::info!("fwupd's progress: {error}");
            return Vec::new();
        }
    };
    let (interface, values, _) = changed;
    if interface != bus::INTERFACE {
        return Vec::new();
    }
    let number = |name: &str| values.get(name).and_then(|value| u32::try_from(value).ok());
    let status = number(STATUS).map(|status| Heard::Status(FwupdStatus::from(status)));
    let percentage = number(PERCENTAGE).map(Heard::Percentage);
    status.into_iter().chain(percentage).collect()
}
