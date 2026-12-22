use std::ops::RangeInclusive;

use serde_json::{Map, Value, json};

use super::glass::{self, BEND_RANGE, CUSTOM, DARKEN_RANGE, Look, MOST_GROUND};
use super::glass_presets::GlassPresets;
use crate::mailbox::CmdError;
use crate::modules::theme::choice::Choice;
use crate::modules::theme::settings_file::{
    Entry, PANEL_BEND, PANEL_DARKEN, PANEL_EDGE, PANEL_GLASS, PANEL_GROUND, PANEL_RIM,
    WindowsSetting,
};

const FOLLOW: &str = "follow";
const CLEAR_CHOICE: &str = "clear";
const GROUND_RANGE: RangeInclusive<i64> = 10..=MOST_GROUND;

pub(super) const PANEL_GLASSES: Choice = Choice {
    key: PANEL_GLASS,
    names: &[FOLLOW, "solid", "frosted", CLEAR_CHOICE, CUSTOM],
    default: CLEAR_CHOICE,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PanelLook {
    pub ground: i64,
    pub darken: i64,
    pub bend: i64,
    pub rim: bool,
}

fn published_presets(presets: &GlassPresets, bend_installed: bool) -> Value {
    let numbers: Map<String, Value> = presets
        .panels
        .all()
        .iter()
        .map(|(name, look)| ((*name).to_string(), look.floored(bend_installed).numbers()))
        .collect();
    Value::Object(numbers)
}

fn choice_in_effect(saved: &WindowsSetting) -> &str {
    PANEL_GLASSES.in_effect(saved.panel_glass.as_deref())
}

impl PanelLook {
    fn following(windows: Look, presets: &GlassPresets, bend_installed: bool) -> PanelLook {
        PanelLook {
            ground: glass::ground(presets, windows.focused, bend_installed),
            darken: windows.darken,
            bend: windows.bend,
            rim: windows.rim,
        }
    }

    fn named(name: &str, windows: &WindowsGlass) -> Option<PanelLook> {
        if name == FOLLOW {
            return Some(PanelLook::following(
                windows.look,
                &windows.presets,
                windows.bend_installed,
            ));
        }
        windows.presets.panels.named(name)
    }

    fn saved(saved: &WindowsSetting, missing: PanelLook) -> PanelLook {
        let number = |value: Option<i64>, fallback: i64, range: RangeInclusive<i64>| {
            value
                .unwrap_or(fallback)
                .clamp(*range.start(), *range.end())
        };
        PanelLook {
            ground: number(saved.panel_ground, missing.ground, GROUND_RANGE),
            darken: number(saved.panel_darken, missing.darken, DARKEN_RANGE),
            bend: number(saved.panel_bend, missing.bend, BEND_RANGE),
            rim: saved.panel_rim.unwrap_or(missing.rim),
        }
    }

    pub(super) fn in_effect(
        saved: &WindowsSetting,
        presets: &GlassPresets,
        bend_installed: bool,
    ) -> PanelLook {
        let choice = choice_in_effect(saved);
        let look = if choice == FOLLOW {
            PanelLook::following(Look::in_effect(saved, presets), presets, bend_installed)
        } else {
            let missing = presets.panels.named(choice).unwrap_or(presets.panels.clear);
            PanelLook::saved(saved, missing)
        };
        look.floored(bend_installed)
    }

    fn floored(self, bend_installed: bool) -> PanelLook {
        PanelLook {
            ground: self.ground.max(glass::least_ground(bend_installed)),
            ..self
        }
    }

    pub(super) fn published(
        self,
        saved: &WindowsSetting,
        presets: &GlassPresets,
        bend_installed: bool,
    ) -> Value {
        let mut shown = self.numbers();
        shown["blur"] = json!(self.compositor_blur(saved, presets));
        shown["choice"] = json!(choice_in_effect(saved));
        shown["least_ground"] = json!(glass::least_ground(bend_installed));
        shown["presets"] = published_presets(presets, bend_installed);
        shown
    }

    fn compositor_blur(self, saved: &WindowsSetting, presets: &GlassPresets) -> i64 {
        let windows_blur = Look::in_effect(saved, presets).blur;
        if windows_blur == 0 && self.ground < MOST_GROUND {
            return presets.windows.frosted.blur;
        }
        windows_blur
    }

    fn numbers(self) -> Value {
        json!({
            "ground": self.ground,
            "darken": self.darken,
            "bend": self.bend,
            "rim": self.rim,
        })
    }

    fn entries(self, presets: &GlassPresets) -> [(&'static str, Entry); 5] {
        [
            (PANEL_GROUND, Entry::Integer(self.ground)),
            edge_entry(glass::panel_edge(presets, self.ground)),
            (PANEL_DARKEN, Entry::Integer(self.darken)),
            (PANEL_BEND, Entry::Integer(self.bend)),
            (PANEL_RIM, Entry::Flag(self.rim)),
        ]
    }
}

pub(super) fn edge_out_of_step(
    saved: &WindowsSetting,
    presets: &GlassPresets,
    bend_installed: bool,
) -> Option<i64> {
    let ground = PanelLook::in_effect(saved, presets, bend_installed).ground;
    let edge = glass::panel_edge(presets, ground);
    (saved.panel_edge.unwrap_or(glass::FULL_EDGE) != edge).then_some(edge)
}

pub(super) fn edge_entry(edge: i64) -> (&'static str, Entry) {
    (PANEL_EDGE, Entry::Integer(edge))
}

pub(super) struct WindowsGlass {
    pub look: Look,
    pub presets: GlassPresets,
    pub bend_installed: bool,
}

pub(super) fn entries(
    args: &Value,
    saved: &WindowsSetting,
    windows: &WindowsGlass,
) -> Result<Vec<(&'static str, Entry)>, CmdError> {
    let asked = args
        .get(PANEL_GLASS)
        .map(|name| PANEL_GLASSES.entry(name))
        .transpose()?;
    let asked_name = match &asked {
        Some(Entry::Text(name)) => Some(name.as_str()),
        _ => None,
    };
    let choice = asked_name.unwrap_or_else(|| choice_in_effect(saved));
    let follows = choice == FOLLOW;
    let mut look = PanelLook::named(choice, windows)
        .unwrap_or_else(|| PanelLook::in_effect(saved, &windows.presets, windows.bend_installed));
    let changed_by_number = numbers_asked(args, &mut look)?;
    let mut entries = Vec::new();
    if changed_by_number {
        entries.push((PANEL_GLASS, Entry::Text(CUSTOM.into())));
        entries.extend(look.entries(&windows.presets));
    } else if let Some(asked_choice) = asked {
        entries.push((PANEL_GLASS, asked_choice));
        entries.extend(look.entries(&windows.presets));
    } else if follows && look != PanelLook::saved(saved, look) {
        entries.extend(look.entries(&windows.presets));
    }
    Ok(entries)
}

fn numbers_asked(args: &Value, look: &mut PanelLook) -> Result<bool, CmdError> {
    let mut changed = false;
    for (key, range, slot) in [
        (PANEL_GROUND, GROUND_RANGE, &mut look.ground),
        (PANEL_DARKEN, DARKEN_RANGE, &mut look.darken),
        (PANEL_BEND, BEND_RANGE, &mut look.bend),
    ] {
        if let Some(value) = args.get(key) {
            *slot = glass::ranged(key, value, range)?;
            changed = true;
        }
    }
    if let Some(value) = args.get(PANEL_RIM) {
        look.rim = value
            .as_bool()
            .ok_or_else(|| CmdError::bad_request(format!("{PANEL_RIM}: true or false")))?;
        changed = true;
    }
    Ok(changed)
}

#[cfg(test)]
mod tests;
