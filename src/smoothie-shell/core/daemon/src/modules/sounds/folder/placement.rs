use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Map, Value, json};

use super::super::catalog::{CONVERTED_EXTENSION, Cut, Remote, SMOOTHIE_THEME, Source};
use super::super::choice::{Chosen, Effective};
use super::super::events::EventId;
use super::super::fetching;
use super::slot::Slot;
use super::{PLACEMENT_FILE, VARIANTS};
use crate::modules::clicks::Cuts;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Download {
    pub theme: String,
    pub remote: Remote,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Placed {
    pub key: String,
    pub file: String,
    pub download: Option<Download>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Placement(pub(super) BTreeMap<Slot, Placed>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Missing {
    pub slot: Slot,
    pub theme: String,
    pub remote: Remote,
}

struct Wanted<'effective> {
    slot: Slot,
    theme: &'effective str,
    source: &'effective Source,
}

fn installed_extension(path: &Path) -> &str {
    path.extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or(CONVERTED_EXTENSION)
}

fn wanted_slots(effective: &Effective) -> Vec<Wanted<'_>> {
    let mut wanted = Vec::new();
    for (event, chosen) in &effective.0 {
        let theme = chosen.theme.as_str();
        wanted.push(Wanted {
            slot: Slot::Main(*event),
            theme,
            source: &chosen.source,
        });
        for (cut, source) in chosen.variants.iter().flat_map(|cuts| cuts.entries()) {
            wanted.push(Wanted {
                slot: Slot::Variant(*event, cut),
                theme,
                source,
            });
        }
    }
    wanted
}

fn placed_for(wanted: &Wanted<'_>) -> Option<Placed> {
    let stem = wanted.slot.stem();
    match (wanted.slot, wanted.source) {
        (Slot::Main(_), Source::Installed(_)) if wanted.theme == SMOOTHIE_THEME => None,
        (Slot::Variant(..), Source::Installed(_)) => None,
        (Slot::Main(_), Source::Installed(path)) => Some(Placed {
            key: path.display().to_string(),
            file: format!("{stem}.{}", installed_extension(path)),
            download: None,
        }),
        (_, Source::Remote(remote)) => Some(Placed {
            key: remote.key(),
            file: format!("{stem}.{}", remote.extension()),
            download: Some(Download {
                theme: wanted.theme.to_string(),
                remote: remote.clone(),
            }),
        }),
    }
}

fn download_from(listed: &Value) -> Option<Download> {
    let millis = |key: &str| listed.get(key)?.as_u64().map(Duration::from_millis);
    let cut = millis("start_ms")
        .zip(millis("length_ms"))
        .map(|(start, length)| Cut { start, length });
    Some(Download {
        theme: listed.get("theme")?.as_str()?.to_string(),
        remote: Remote {
            url: listed.get("url")?.as_str()?.to_string(),
            cut,
        },
    })
}

fn placed_from(listed: &Value) -> Option<Placed> {
    let key = listed.get("key")?.as_str()?.to_string();
    Some(Placed {
        file: listed.get("file")?.as_str()?.to_string(),
        download: download_from(listed).filter(|download| download.remote.key() == key),
        key,
    })
}

fn described(placed: &Placed) -> Value {
    let mut described = json!({"key": placed.key, "file": placed.file});
    if let Some(Download { theme, remote }) = &placed.download {
        described["theme"] = json!(theme);
        described["url"] = json!(remote.url);
        if let Some(cut) = remote.cut {
            described["start_ms"] = json!(cut.start.as_millis());
            described["length_ms"] = json!(cut.length.as_millis());
        }
    }
    described
}

fn variants_listed(listed: &Map<String, Value>) -> Vec<(Slot, Placed)> {
    let Some(Value::Object(events)) = listed.get(VARIANTS) else {
        return Vec::new();
    };
    let mut placed = Vec::new();
    for (event, cuts) in events {
        let (Some(event), Some(cuts)) = (EventId::known(event), cuts.as_object()) else {
            continue;
        };
        for (cut, listed) in cuts {
            if let (Ok(cut), Some(file)) = (cut.parse(), placed_from(listed)) {
                placed.push((Slot::Variant(event, cut), file));
            }
        }
    }
    placed
}

impl Placement {
    #[must_use]
    pub(crate) fn read(folder: &Path) -> Placement {
        let path = folder.join(PLACEMENT_FILE);
        let Ok(text) = fs::read_to_string(&path) else {
            return Placement::default();
        };
        let Ok(Value::Object(listed)) = serde_json::from_str::<Value>(&text) else {
            log::warn!(
                "{}: not a JSON object; every sound is fetched again",
                path.display()
            );
            return Placement::default();
        };
        let mains = listed.iter().filter_map(|(event, placed)| {
            Some((Slot::Main(EventId::known(event)?), placed_from(placed)?))
        });
        let placed = mains.chain(variants_listed(&listed)).collect();
        Placement(placed)
    }

    pub(super) fn as_json(&self) -> Value {
        let mut listed = Map::new();
        let mut variants: Map<String, Value> = Map::new();
        for (slot, placed) in &self.0 {
            let described = described(placed);
            match slot {
                Slot::Main(event) => {
                    listed.insert(event.to_string(), described);
                }
                Slot::Variant(event, cut) => {
                    let cuts = variants
                        .entry(event.to_string())
                        .or_insert_with(|| json!({}));
                    cuts[cut.to_string()] = described;
                }
            }
        }
        if !variants.is_empty() {
            listed.insert(VARIANTS.into(), Value::Object(variants));
        }
        Value::Object(listed)
    }

    fn download_of(&self, slot: Slot, theme: &str) -> Option<Source> {
        let download = self.0.get(&slot)?.download.as_ref()?;
        (download.theme == theme).then(|| Source::Remote(download.remote.clone()))
    }

    #[must_use]
    pub(crate) fn kept(&self, theme: &str, event: EventId) -> Option<Chosen> {
        let source = self.download_of(Slot::Main(event), theme)?;
        let variants = self.0.keys().filter_map(|slot| match slot {
            Slot::Variant(of, cut) if *of == event => Some((*cut, self.download_of(*slot, theme)?)),
            _ => None,
        });
        Some(Chosen {
            theme: theme.to_string(),
            source,
            variants: Cuts::from_entries(variants),
        })
    }

    #[must_use]
    pub(crate) fn file_to_play(
        &self,
        folder: &Path,
        slot: Slot,
        source: &Source,
    ) -> Option<PathBuf> {
        match source {
            Source::Installed(path) => Some(path.clone()),
            Source::Remote(remote) => {
                let placed = self
                    .0
                    .get(&slot)
                    .filter(|placed| placed.key == remote.key())?;
                Some(slot.dir(folder).join(&placed.file))
            }
        }
    }

    #[must_use]
    pub(crate) fn to_fetch(&self, effective: &Effective) -> Vec<Missing> {
        wanted_slots(effective)
            .into_iter()
            .filter_map(|wanted| match wanted.source {
                Source::Remote(remote) => Some((wanted.slot, wanted.theme, remote)),
                Source::Installed(_) => None,
            })
            .filter(|(slot, _, remote)| {
                self.0
                    .get(slot)
                    .is_none_or(|placed| placed.key != remote.key())
            })
            .map(|(slot, theme, remote)| Missing {
                slot,
                theme: theme.to_string(),
                remote: remote.clone(),
            })
            .collect()
    }

    pub(super) fn after(effective: &Effective) -> Placement {
        let placed = wanted_slots(effective)
            .iter()
            .filter_map(|wanted| Some((wanted.slot, placed_for(wanted)?)))
            .collect();
        Placement(placed)
    }

    pub(super) fn sounding(&self, folder: &Path) -> Placement {
        let sounding = self
            .0
            .iter()
            .filter(|(slot, placed)| {
                let file = slot.dir(folder).join(&placed.file);
                let sounds = fetching::looks_like_sound(&file);
                if !sounds {
                    log::info!("{} isn't a sound file; fetching it again", file.display());
                }
                sounds
            })
            .map(|(slot, placed)| (*slot, placed.clone()))
            .collect();
        Placement(sounding)
    }
}
