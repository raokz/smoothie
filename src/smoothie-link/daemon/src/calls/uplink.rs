use std::io;
use std::process::Stdio;
use std::time::Duration;

use serde_json::Value;
use tokio::process::Command;
use tokio::time;

const NODE: &str = "PipeWire:Interface:Node";
const UPLINKS: [&str; 2] = ["Stream/Input/Audio", "Audio/Sink"];
const RUN_LIMIT: Duration = Duration::from_secs(3);

pub(super) fn uplink_node(objects: &[Value], address: &str) -> Option<u64> {
    let named = address.replace(':', "_");
    objects
        .iter()
        .filter(|object| object["type"] == NODE)
        .filter(|object| {
            object["info"]["props"]["media.class"]
                .as_str()
                .is_some_and(|class| UPLINKS.contains(&class))
        })
        .find(|object| {
            let props = &object["info"]["props"];
            let by_address = props["api.bluez5.address"]
                .as_str()
                .is_some_and(|its| its.eq_ignore_ascii_case(address));
            let by_name = props["node.name"].as_str().is_some_and(|name| {
                name.to_ascii_uppercase()
                    .contains(&named.to_ascii_uppercase())
            });
            by_address || by_name
        })
        .and_then(|object| object["id"].as_u64())
}

pub(super) async fn set_muted(address: &str, muted: bool) -> io::Result<()> {
    let dump = time::timeout(
        RUN_LIMIT,
        Command::new("pw-dump")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .output(),
    )
    .await
    .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "pw-dump took too long"))??;
    let objects: Vec<Value> = serde_json::from_slice(&dump.stdout)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let id = uplink_node(&objects, address)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no sound node to the phone"))?;
    let status = time::timeout(
        RUN_LIMIT,
        Command::new("wpctl")
            .args(["set-mute", &id.to_string(), if muted { "1" } else { "0" }])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .kill_on_drop(true)
            .status(),
    )
    .await
    .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "wpctl took too long"))??;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("wpctl ended with {status}")))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const ADDRESS: &str = "40:DE:00:00:00:01";

    fn node(id: u64, class: &str, props: &Value) -> Value {
        let mut all = json!({"media.class": class});
        for (key, value) in props.as_object().expect("props") {
            all[key] = value.clone();
        }
        json!({"id": id, "type": NODE, "info": {"props": all}})
    }

    #[test]
    fn the_sink_that_carries_the_mic_to_the_phone_is_found_by_its_address() {
        let objects = vec![
            node(40, "Audio/Sink", &json!({"node.name": "alsa_output.pci"})),
            node(51, "Audio/Source", &json!({"api.bluez5.address": ADDRESS})),
            node(
                52,
                "Audio/Sink",
                &json!({"api.bluez5.address": "40:de:00:00:00:01"}),
            ),
        ];
        assert_eq!(uplink_node(&objects, ADDRESS), Some(52));
    }

    #[test]
    fn the_stream_pipewire_makes_for_a_phones_call_is_the_uplink() {
        let objects = vec![
            node(
                168,
                "Stream/Output/Audio",
                &json!({"api.bluez5.address": ADDRESS, "node.name": "bluez_input.40_DE_00_00_00_01.0"}),
            ),
            node(
                159,
                "Stream/Input/Audio",
                &json!({"api.bluez5.address": ADDRESS, "node.name": "bluez_output.40_DE_00_00_00_01.1"}),
            ),
        ];
        assert_eq!(uplink_node(&objects, ADDRESS), Some(159));
        assert_eq!(uplink_node(&objects[..1], ADDRESS), None);
    }

    #[test]
    fn a_node_named_after_the_address_counts_and_other_phones_do_not() {
        let objects = vec![
            node(
                60,
                "Audio/Sink",
                &json!({"node.name": "bluez_output.40_DE_00_00_00_02.1"}),
            ),
            node(
                61,
                "Audio/Sink",
                &json!({"node.name": "bluez_output.40_DE_00_00_00_01.1"}),
            ),
        ];
        assert_eq!(uplink_node(&objects, ADDRESS), Some(61));
        assert_eq!(uplink_node(&objects[..1], ADDRESS), None);
        assert_eq!(uplink_node(&[], ADDRESS), None);
    }
}
