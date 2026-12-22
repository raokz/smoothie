use serde_json::{Value, json};

use super::catalog::Feature;
use super::off_list::OffList;
use crate::hub::Hub;
use crate::mailbox::CmdError;

const EXT_TOPIC: &str = "ext";
const EXT_SWITCH: &str = "ext.switch";
const GLYPH: &str = "extensions";
const PAGE: &str = "extensions";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct ExtensionFeatures {
    pub features: Vec<Feature>,
    pub off: Vec<String>,
    extensions: Vec<Extension>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Extension {
    id: String,
    feature: String,
}

impl ExtensionFeatures {
    #[must_use]
    pub(super) fn of(hub: &Hub) -> ExtensionFeatures {
        hub.get(EXT_TOPIC)
            .map(|installed| ExtensionFeatures::from_topic(&installed))
            .unwrap_or_default()
    }

    #[must_use]
    pub(super) fn from_topic(topic: &Value) -> ExtensionFeatures {
        let mut found = ExtensionFeatures::default();
        let rows = topic
            .get("installed")
            .and_then(Value::as_array)
            .into_iter()
            .flatten();
        for row in rows {
            let text = |key: &str| row.get(key).and_then(Value::as_str).map(str::to_string);
            let (Some(id), Some(surface), Some(unit), Some(slice)) =
                (text("id"), text("surface"), text("unit"), text("slice"))
            else {
                continue;
            };
            let feature = Feature {
                name: text("name").unwrap_or_else(|| id.clone()),
                glyph: GLYPH.into(),
                page: Some(PAGE.into()),
                slice: Some(slice),
                units: vec![unit],
                switch: true,
                id: surface,
                ..Feature::default()
            };
            if row.get("on").and_then(Value::as_bool) == Some(false) {
                found.off.push(feature.id.clone());
            }
            found.extensions.push(Extension {
                id,
                feature: feature.id.clone(),
            });
            found.features.push(feature);
        }
        found
    }

    #[must_use]
    pub(super) fn with_off(&self, off: &OffList) -> OffList {
        let mut all = off.clone();
        for id in &self.off {
            all.set(id, false);
        }
        all
    }

    #[must_use]
    pub(super) fn extension_of(&self, feature: &str) -> Option<&str> {
        self.extensions
            .iter()
            .find(|extension| extension.feature == feature)
            .map(|extension| extension.id.as_str())
    }
}

pub(super) async fn switch(
    hub: &Hub,
    extension: &str,
    feature: &str,
    on: bool,
) -> Result<Value, CmdError> {
    hub.ask(EXT_SWITCH, json!({"id": extension, "on": on}))
        .await
        .map_err(|_| CmdError::unavailable("the extensions module stopped".into()))??;
    let (turned_off, turned_on) = if on {
        (Vec::new(), vec![feature])
    } else {
        (vec![feature], Vec::new())
    };
    Ok(json!({"off": turned_off, "on": turned_on}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, name: &str, on: bool) -> Value {
        json!({
            "id": id,
            "surface": format!("ext.{id}"),
            "name": name,
            "on": on,
            "unit": format!("smoothie-ext@{}.service", id.replace('-', "\\x2d")),
            "slice": format!("app-smoothie\\x2dextensions-{}.slice", id.replace('-', "\\x2d")),
        })
    }

    #[test]
    fn each_installed_extension_is_a_feature_named_as_the_ext_topic_says() {
        let topic = json!({"installed": [
            row("claude", "Claude", true),
            row("my-notes", "Notes", false),
        ]});
        let found = ExtensionFeatures::from_topic(&topic);
        let notes = &found.features[1];
        assert_eq!(
            (notes.id.as_str(), notes.name.as_str(), notes.glyph.as_str()),
            ("ext.my-notes", "Notes", "extensions")
        );
        assert_eq!(notes.page.as_deref(), Some("extensions"));
        assert_eq!(
            notes.slice.as_deref(),
            Some("app-smoothie\\x2dextensions-my\\x2dnotes.slice")
        );
        assert_eq!(notes.units, ["smoothie-ext@my\\x2dnotes.service"]);
        assert!(notes.switch && notes.requires.is_empty());
        let off = found.with_off(&OffList::default());
        assert!(off.is_off("ext.my-notes"));
        assert!(!off.is_off("ext.claude"));
        assert_eq!(found.extension_of("ext.my-notes"), Some("my-notes"));
        assert_eq!(found.extension_of("dictation"), None);
        assert_eq!(
            ExtensionFeatures::from_topic(&json!(null)),
            ExtensionFeatures::default()
        );
    }
}
