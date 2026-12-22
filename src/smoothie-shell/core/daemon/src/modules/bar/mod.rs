mod item_runs;
mod numbering;
mod places;
mod shape;
mod zero_icon;

use std::time::Duration;

use serde_json::{Value, json};
use smoothie_core_proto::Kind;

use crate::mailbox::{Cmd, CmdError};
use crate::module::{BoxFuture, Ctx, Module};
use crate::modules::hypr::socket;
use crate::modules::theme::choice::Choice;
use crate::modules::theme::settings_file::{
    BAR, BAR_END, BAR_LOGO, BAR_NUMBERING, BAR_SHORTCUTS, BAR_SOLID, BAR_START, BAR_WORKSPACES,
    BAR_ZERO_ICON, BarSetting, Entry,
};
use crate::modules::theme::trial::{Mode, SettingsFiles};

pub use item_runs::{At, ExtensionItem, Run, Spot};
use item_runs::{ITEMS, ItemRuns};
pub use numbering::Numbering;
use numbering::{FROM_ONE, FROM_ZERO};
use places::{End, LOGO_ENDS, Place, Places, WORKSPACES_PLACES};
use shape::{Look, SHAPES};
use zero_icon::ZeroIcon;

pub const TOPIC: &str = "bar";
const NUMBERINGS: Choice = Choice {
    key: BAR_NUMBERING,
    names: &[FROM_ZERO, FROM_ONE],
    default: FROM_ZERO,
};
const CHOICES: [Choice; 3] = [NUMBERINGS, WORKSPACES_PLACES, LOGO_ENDS];
const PLACE_KEYS: [&str; 4] = [BAR_WORKSPACES, BAR_LOGO, BAR_START, BAR_END];
const BIND_WORKSPACE_KEYS: &str = "smoothie_bind_workspace_keys()";
const EVAL_TIMEOUT: Duration = Duration::from_secs(1);
const DEFAULT_SHORTCUTS: bool = true;

pub struct Bar {
    pub extension_items: Vec<ExtensionItem>,
}

impl Module for Bar {
    fn id(&self) -> &'static str {
        "bar"
    }

    fn topics(&self) -> Vec<(String, Kind)> {
        vec![(TOPIC.into(), Kind::State)]
    }

    fn latest_key(&self, _verb: &str, _args: &Value) -> Option<String> {
        None
    }

    fn run(&self, ctx: Ctx) -> BoxFuture {
        let defaults = ItemRuns::defaults(&self.extension_items);
        Box::pin(async move {
            let files = SettingsFiles::of(&ctx.opts.dir);
            let saved = files.clone();
            let chosen =
                tokio::task::spawn_blocking(move || saved.in_effect_or_default().bar).await?;
            ctx.state(TOPIC, shown(&chosen, &defaults));
            let bar = Saving {
                ctx: &ctx,
                files: &files,
                defaults: &defaults,
            };
            loop {
                let cmd = ctx.cmd().await;
                match cmd.verb.as_str() {
                    "bar.set" => bar.set(cmd).await,
                    "bar.reset_places" => bar.reset_places(cmd).await,
                    verb => cmd
                        .reply
                        .err(CmdError::unknown(format!("no command {verb}"))),
                }
            }
        })
    }
}

#[must_use]
fn shown(chosen: &BarSetting, defaults: &ItemRuns) -> Value {
    let workspaces = chosen.workspaces.as_deref();
    let logo = chosen.logo.as_deref();
    let items = defaults.in_effect(&chosen.start, &chosen.end);
    let (place, end) = (Place::of_workspaces(workspaces), End::of_logo(logo));
    let look = Look::in_effect(chosen);
    json!({
        "shape": look.shape,
        "solid": look.solid,
        "shortcuts": chosen.shortcuts.unwrap_or(DEFAULT_SHORTCUTS),
        "numbering": NUMBERINGS.in_effect(chosen.numbering.as_deref()),
        "zero_icon": ZeroIcon::in_effect(chosen.zero_icon.as_deref()).key,
        "zero_icons": ZeroIcon::listed(),
        "workspaces": WORKSPACES_PLACES.in_effect(workspaces),
        "logo": LOGO_ENDS.in_effect(logo),
        "items": items.shown(),
        "moved": places::moved(&items, defaults, place, end),
        "places": Places::derived(&items, place, end).shown(),
    })
}

struct Saving<'a> {
    ctx: &'a Ctx,
    files: &'a SettingsFiles,
    defaults: &'a ItemRuns,
}

impl Saving<'_> {
    async fn set(&self, cmd: Cmd) {
        let asked = match self.ctx.acting() {
            Ok(()) => look_in_effect(self.files)
                .await
                .and_then(|current| entries(&cmd.args, &current, self.defaults)),
            Err(error) => Err(error),
        };
        let saved = match asked {
            Ok(entries) => self.published(entries).await,
            Err(error) => Err(error),
        };
        let renumbered = cmd.args.get(BAR_NUMBERING).is_some();
        let done = match saved {
            Ok(()) if renumbered => workspace_keys_bound().await,
            saved => saved,
        };
        cmd.reply.send(done.map(|()| json!({})));
    }

    async fn reset_places(&self, cmd: Cmd) {
        let entries = Vec::from(PLACE_KEYS.map(|key| (key, Entry::Absent)));
        let done = match self.ctx.acting() {
            Ok(()) => self.published(entries).await,
            Err(error) => Err(error),
        };
        cmd.reply.send(done.map(|()| json!({})));
    }

    async fn published(&self, entries: Vec<(&'static str, Entry)>) -> Result<(), CmdError> {
        let files = self.files.clone();
        let settings =
            tokio::task::spawn_blocking(move || files.written(Mode::Save, BAR, &entries))
                .await
                .map_err(|error| CmdError::new("internal", error.to_string()))?
                .map_err(|error| CmdError::new("failed", error.to_string()))?;
        self.ctx.state(TOPIC, shown(&settings.bar, self.defaults));
        Ok(())
    }
}

async fn look_in_effect(files: &SettingsFiles) -> Result<Look, CmdError> {
    let files = files.clone();
    let chosen = tokio::task::spawn_blocking(move || files.in_effect_or_default().bar)
        .await
        .map_err(|error| CmdError::new("internal", error.to_string()))?;
    Ok(Look::in_effect(&chosen))
}

fn entries(
    args: &Value,
    current: &Look,
    defaults: &ItemRuns,
) -> Result<Vec<(&'static str, Entry)>, CmdError> {
    let mut entries = shape::entries(args, current)?;
    for choice in &CHOICES {
        if let Some(asked) = args.get(choice.key) {
            entries.push((choice.key, choice.entry(asked)?));
        }
    }
    if let Some(asked) = args.get(BAR_ZERO_ICON) {
        entries.push((BAR_ZERO_ICON, ZeroIcon::entry(asked)?));
    }
    if let Some(asked) = args.get(ITEMS) {
        entries.extend(defaults.entries(asked)?);
    }
    if let Some(asked) = args.get(BAR_SHORTCUTS) {
        entries.push((
            BAR_SHORTCUTS,
            Entry::Flag(flag_asked(BAR_SHORTCUTS, asked)?),
        ));
    }
    if entries.is_empty() {
        let mut keys = vec![SHAPES.key, BAR_SOLID, BAR_SHORTCUTS];
        keys.extend(CHOICES.iter().map(|choice| choice.key));
        keys.extend([BAR_ZERO_ICON, ITEMS]);
        return Err(CmdError::bad_request(format!("any of {}", keys.join(", "))));
    }
    Ok(entries)
}

fn flag_asked(key: &str, asked: &Value) -> Result<bool, CmdError> {
    asked
        .as_bool()
        .ok_or_else(|| CmdError::bad_request(format!("{key}: true or false")))
}

async fn workspace_keys_bound() -> Result<(), CmdError> {
    let answer = socket::eval_within(BIND_WORKSPACE_KEYS, EVAL_TIMEOUT)
        .await
        .map_err(|error| CmdError::new("failed", format!("Hyprland: {error}")))?;
    if answer == "ok" {
        Ok(())
    } else {
        Err(CmdError::new("failed", format!("Hyprland: {answer}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOLID_FULL_BAR: Look = Look {
        shape: "full",
        solid: true,
    };

    #[test]
    fn a_change_names_any_of_the_bar_choices() {
        let asked = entries(
            &json!({"numbering": "from_one", "zero_icon": "rocket"}),
            &SOLID_FULL_BAR,
            &ItemRuns::default(),
        )
        .unwrap();
        assert_eq!(
            asked,
            [
                (BAR_NUMBERING, Entry::Text("from_one".into())),
                (BAR_ZERO_ICON, Entry::Text("rocket".into()))
            ]
        );
        let asked = entries(
            &json!({"logo": "right", "workspaces": "left"}),
            &SOLID_FULL_BAR,
            &ItemRuns::default(),
        )
        .unwrap();
        assert_eq!(
            asked,
            [
                (BAR_WORKSPACES, Entry::Text("left".into())),
                (BAR_LOGO, Entry::Text("right".into()))
            ]
        );
        for wrong in [
            json!({}),
            json!({"numbering": "from_two"}),
            json!({"numbering": 1}),
            json!({"zero_icon": "comet"}),
            json!({"shape": "floating", "zero_icon": "comet"}),
            json!({"workspaces": "top"}),
            json!({"logo": "middle"}),
            json!({"workspaces": "left", "logo": "top"}),
            json!({"items": {"start": [], "end": []}}),
            json!({"shape": "floating", "items": {"start": ["calendar"]}}),
            json!({"shortcuts": "off"}),
        ] {
            assert_eq!(
                entries(&wrong, &SOLID_FULL_BAR, &ItemRuns::default())
                    .unwrap_err()
                    .code,
                "bad_request",
                "{wrong}"
            );
        }
    }

    #[test]
    fn the_notification_shortcuts_are_on_until_turned_off() {
        assert_eq!(
            shown(&BarSetting::default(), &ItemRuns::default())["shortcuts"],
            json!(true)
        );
        let asked = entries(
            &json!({"shortcuts": false}),
            &SOLID_FULL_BAR,
            &ItemRuns::default(),
        )
        .unwrap();
        assert_eq!(asked, [(BAR_SHORTCUTS, Entry::Flag(false))]);
        let chosen = BarSetting {
            shortcuts: Some(false),
            ..BarSetting::default()
        };
        assert_eq!(
            shown(&chosen, &ItemRuns::default())["shortcuts"],
            json!(false)
        );
    }

    #[test]
    fn an_order_is_saved_as_both_runs_beside_the_other_choices() {
        let every = ItemRuns::default().together();
        let asked = entries(
            &json!({"logo": "right", "items": {"start": [], "end": every}}),
            &SOLID_FULL_BAR,
            &ItemRuns::default(),
        );
        let keys: Vec<&str> = asked.unwrap().into_iter().map(|(key, _)| key).collect();
        assert_eq!(keys, [BAR_LOGO, BAR_START, BAR_END]);
    }

    #[test]
    fn nothing_saved_shows_todays_bar() {
        let state = shown(&BarSetting::default(), &ItemRuns::default());
        assert_eq!(
            (
                &state["shape"],
                &state["solid"],
                &state["numbering"],
                &state["zero_icon"]
            ),
            (
                &json!("full"),
                &json!(false),
                &json!("from_zero"),
                &json!("book")
            )
        );
        assert_eq!(
            (&state["workspaces"], &state["logo"]),
            (&json!("middle"), &json!("left"))
        );
        assert_eq!(
            state["places"],
            Places::derived(&ItemRuns::default(), Place::Middle, End::Left).shown()
        );
        assert_eq!(state["items"], ItemRuns::default().shown());
        assert_eq!(state["moved"], json!(false));
    }

    #[test]
    fn a_saved_order_is_in_effect_and_shows_as_moved() {
        let chosen = BarSetting {
            workspaces: Some("left".into()),
            start: vec!["media".into()],
            ..BarSetting::default()
        };
        let state = shown(&chosen, &ItemRuns::default());
        assert_eq!(state["items"]["start"], json!(["media", "calendar"]));
        assert_eq!(state["moved"], json!(true));
        assert_eq!(
            state["places"]["right"][0].as_array().unwrap()[..2],
            [json!("media"), json!("calendar")]
        );
    }
}
