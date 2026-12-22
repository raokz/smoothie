use std::collections::BTreeMap;

use super::endpoints::{self, Kind, Level, NodeIn};
use super::pw::Dict;
use crate::modules::sounds::SYSTEM_SOUND_PROPERTY;

const RUNNING: i32 = 3;

fn stream(props: &[(&str, &str)]) -> Dict {
    let mut stream: Dict = props
        .iter()
        .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
        .collect();
    stream.insert("media.class".into(), "Stream/Output/Audio".into());
    stream
}

#[test]
fn the_shells_own_sounds_are_not_listed_as_apps() {
    let browser = stream(&[("application.name", "Zen")]);
    let alert = stream(&[
        ("application.name", "pw-play"),
        (SYSTEM_SOUND_PROPERTY, "true"),
    ]);
    let keys = stream(&[
        ("application.name", "PipeWire ALSA [smoothie-core]"),
        (SYSTEM_SOUND_PROPERTY, "true"),
    ]);
    let call = stream(&[("application.name", "PipeWire ALSA [smoothie-inbox]")]);
    let nodes: Vec<NodeIn> = [&browser, &alert, &keys, &call]
        .into_iter()
        .zip(40..)
        .map(|(props, id)| NodeIn {
            id,
            props,
            state: RUNNING,
        })
        .collect();
    let apps = endpoints::endpoints(Kind::Stream, &nodes, &BTreeMap::new(), None, &|_| {
        Level::default()
    });
    let labels: Vec<&str> = apps.iter().map(|app| app.label.as_str()).collect();
    assert_eq!(labels, ["Zen", "PipeWire ALSA [smoothie-inbox]"]);
}

fn node(class: &str, props: &[(&str, &str)]) -> Dict {
    let mut node: Dict = props
        .iter()
        .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
        .collect();
    node.insert("media.class".into(), class.into());
    node
}

fn listed(kind: Kind, nodes: &[&Dict]) -> Vec<String> {
    let nodes: Vec<NodeIn> = nodes
        .iter()
        .zip(60..)
        .map(|(props, id)| NodeIn {
            id,
            props,
            state: RUNNING,
        })
        .collect();
    endpoints::endpoints(kind, &nodes, &BTreeMap::new(), None, &|_| Level::default())
        .into_iter()
        .map(|e| e.label)
        .collect()
}

#[test]
fn linked_devices_are_outputs_and_inputs_but_the_streams_that_feed_them_are_not_apps() {
    let speaker = node(
        "Audio/Sink",
        &[
            ("node.name", "smoothie-link.speaker.ABCD1234"),
            ("node.description", "Tab Speaker"),
            ("application.process.binary", "smoothie-link"),
        ],
    );
    let together = node(
        "Audio/Sink",
        &[
            ("node.name", "smoothie-link.together"),
            ("node.description", "Speakers + Tab"),
            ("node.link-group", "combine-sink-4242-10"),
        ],
    );
    let microphone = node(
        "Audio/Source",
        &[
            ("node.name", "smoothie-link.microphone.ABCD1234"),
            ("node.description", "Tab Microphone"),
            ("application.process.binary", "smoothie-link"),
        ],
    );
    let member = node(
        "Stream/Output/Audio",
        &[
            ("application.name", "smoothie-link"),
            ("application.process.binary", "smoothie-link"),
        ],
    );
    let player = node("Stream/Output/Audio", &[("application.name", "Zen")]);
    assert_eq!(
        listed(Kind::Sink, &[&speaker, &together]),
        ["Tab Speaker", "Speakers + Tab"]
    );
    assert_eq!(listed(Kind::Source, &[&microphone]), ["Tab Microphone"]);
    assert_eq!(listed(Kind::Stream, &[&member, &player]), ["Zen"]);
}

#[test]
fn the_one_microphone_is_an_input_and_the_stream_keeping_it_warm_is_no_recording() {
    let microphone = node(
        "Audio/Source",
        &[
            ("node.name", "smoothie.microphone"),
            ("node.description", "Microphone"),
            ("node.link-group", "loopback-4242-17"),
        ],
    );
    let inside = node(
        "Audio/Source",
        &[
            ("node.name", "smoothie.microphone.inside"),
            ("node.description", "Inside"),
            ("node.link-group", "loopback-4242-17"),
        ],
    );
    let warm = node(
        "Stream/Input/Audio",
        &[
            ("node.name", "smoothie.microphone.warm"),
            ("application.name", "Warm"),
        ],
    );
    let recorder = node("Stream/Input/Audio", &[("application.name", "Recorder")]);
    assert_eq!(
        listed(Kind::Source, &[&microphone, &inside]),
        ["Microphone"]
    );
    assert_eq!(listed(Kind::Recording, &[&warm, &recorder]), ["Recorder"]);
}
