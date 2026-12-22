use serde_json::{Value, json};

use super::offer::{Offer, Size};
use crate::util::desktop::AppIndex;

pub(super) struct Screens {
    models: Vec<Value>,
}

impl Screens {
    #[must_use]
    pub(super) fn of(models: Vec<Value>) -> Screens {
        Screens { models }
    }

    #[must_use]
    pub(super) fn size_of(&self, name: &str) -> Option<Size> {
        let model = self.models.iter().find(|model| model["monitor"] == name)?;
        let side = |key: &str| model[key].as_u64().and_then(|n| u32::try_from(n).ok());
        Some(Size {
            width: side("width")?,
            height: side("height")?,
        })
    }

    #[must_use]
    pub(super) fn rows(&self, offer: &Offer, apps: &AppIndex) -> Vec<Value> {
        self.models
            .iter()
            .map(|model| screen_row(model, offer, apps))
            .collect()
    }
}

fn screen_row(model: &Value, offer: &Offer, apps: &AppIndex) -> Value {
    let active = model["active"].as_i64();
    let workspaces = model["workspaces"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|space| space["new"].as_bool() != Some(true))
        .map(|space| workspace_row(space, offer, apps))
        .filter(|row| {
            row["num"].as_i64() == active
                || row["windows"].as_array().is_some_and(|w| !w.is_empty())
        });
    json!({
        "name": model["monitor"],
        "width": model["width"],
        "height": model["height"],
        "focused": model["focused"],
        "active": model["active"],
        "workspaces": workspaces.collect::<Vec<Value>>(),
    })
}

fn workspace_row(space: &Value, offer: &Offer, apps: &AppIndex) -> Value {
    let windows = space["windows"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|window| window["in_view"].as_bool() != Some(false))
        .map(|window| window_row(window, offer, apps));
    json!({
        "num": space["num"],
        "label": space["label"],
        "key": space["key"],
        "windows": windows.collect::<Vec<Value>>(),
    })
}

fn window_row(window: &Value, offer: &Offer, apps: &AppIndex) -> Value {
    let offered = window["address"]
        .as_str()
        .and_then(|address| offer.window_at(address));
    let class = offered.map_or_else(
        || window["class"].as_str().unwrap_or_default(),
        |offered| offered.class.as_str(),
    );
    let entry = apps.entry_for(class);
    let mut row = json!({
        "app": entry.map_or(class, |entry| entry.name.as_str()),
        "icon": entry.and_then(|entry| entry.icon.as_deref()),
        "x": window["x"],
        "y": window["y"],
        "w": window["w"],
        "h": window["h"],
    });
    match offered {
        Some(offered) => row["handle"] = json!(offered.handle),
        None => row["late"] = json!(true),
    }
    row
}
