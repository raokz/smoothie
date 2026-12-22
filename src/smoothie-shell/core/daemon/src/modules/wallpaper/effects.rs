use serde_json::Value;

use super::setting::written;
use crate::mailbox::CmdError;
use crate::modules::theme::settings_file::{EFFECT_PERCENTS, Entry};
use crate::modules::theme::trial::{Mode, SettingsFiles};

const DARKEN: &str = "darken";
const BLUR: &str = "blur";

pub(super) struct Effects {
    darken: Option<i64>,
    blur: Option<i64>,
}

fn percent_of(args: &Value, key: &str) -> Result<Option<i64>, CmdError> {
    let Some(value) = args.get(key).filter(|value| !value.is_null()) else {
        return Ok(None);
    };
    value
        .as_i64()
        .filter(|percent| EFFECT_PERCENTS.contains(percent))
        .map(Some)
        .ok_or_else(|| CmdError::bad_request(format!("{key}: a whole number from 0 to 100")))
}

fn effect_entry(percent: i64) -> Entry {
    if percent == 0 {
        Entry::Absent
    } else {
        Entry::Integer(percent)
    }
}

impl Effects {
    pub(super) fn from_args(args: &Value) -> Result<Effects, CmdError> {
        let effects = Effects {
            darken: percent_of(args, DARKEN)?,
            blur: percent_of(args, BLUR)?,
        };
        if effects.darken.is_none() && effects.blur.is_none() {
            return Err(CmdError::bad_request(
                "darken or blur: 0 to 100, at least one".into(),
            ));
        }
        Ok(effects)
    }

    fn entries(&self) -> Vec<(&'static str, Entry)> {
        [(DARKEN, self.darken), (BLUR, self.blur)]
            .into_iter()
            .filter_map(|(key, percent)| Some((key, effect_entry(percent?))))
            .collect()
    }

    pub(super) async fn saved(&self, files: &SettingsFiles) -> Result<(), CmdError> {
        written(files, Mode::Save, self.entries()).await.map(drop)
    }
}
