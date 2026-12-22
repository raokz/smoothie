use std::fs;
use std::io;
use std::path::PathBuf;

use serde_json::{Value, json};
use smoothie_ext::Core;
use smoothie_ext::util::remove_if_present;

const LID_AWAKE: &str = "lid-awake";
const ICON: &str = "smoothie-ext-claude";
pub(super) const LID_TOPIC: &str = "arrangement.lid";

#[derive(Clone, PartialEq, Eq)]
struct Asked {
    lid: bool,
    why: String,
}

pub(super) struct Awake {
    dir: PathBuf,
    core: Core,
    hold: Option<u64>,
    asked: Option<Asked>,
    lid_shut: Option<bool>,
}

impl Awake {
    pub(super) fn new(dir: PathBuf, core: Core) -> Awake {
        Awake {
            dir,
            core,
            hold: None,
            asked: None,
            lid_shut: None,
        }
    }

    pub(super) fn lid_awake(&self) -> bool {
        self.dir.join(LID_AWAKE).exists()
    }

    pub(super) fn set_lid_awake(&self, on: bool) -> io::Result<()> {
        let armed = self.dir.join(LID_AWAKE);
        if on {
            fs::create_dir_all(&self.dir)?;
            fs::write(armed, b"")
        } else {
            remove_if_present(&armed)
        }
    }

    pub(super) async fn held_for(&mut self, why: Option<String>) {
        let wanted = why.map(|why| Asked {
            lid: self.lid_awake(),
            why,
        });
        if wanted == self.asked {
            return;
        }
        let done = match (&wanted, self.hold) {
            (None, Some(id)) => {
                let released = self.ask("power.release", json!({"id": id})).await.is_some();
                if released {
                    self.hold = None;
                }
                released
            }
            (Some(asked), held) => {
                let what = if asked.lid {
                    json!(["sleep", "lid"])
                } else {
                    json!(["sleep"])
                };
                let mut args = json!({"what": what, "why": asked.why, "icon": ICON});
                if let Some(id) = held {
                    args["id"] = id.into();
                }
                let made = self.ask("power.inhibit", args).await;
                let made = made.and_then(|answer| answer["id"].as_u64());
                if made.is_some() {
                    self.hold = made;
                }
                made.is_some()
            }
            (None, None) => true,
        };
        self.asked = if done { wanted } else { None };
    }

    async fn ask(&self, op: &str, args: Value) -> Option<Value> {
        match self.core.call(op, args).await {
            Ok(value) => Some(value),
            Err(failure) => {
                log::warn!("claude: {op}: {}", failure.msg);
                None
            }
        }
    }

    pub(super) fn lid_seen(&mut self, shut: bool) -> bool {
        opened(self.lid_shut.replace(shut), shut)
    }
}

fn opened(was_shut: Option<bool>, shut: bool) -> bool {
    was_shut == Some(true) && !shut
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lid_opens_only_after_it_was_seen_shut() {
        assert!(opened(Some(true), false));
        assert!(!opened(None, false));
        assert!(!opened(Some(false), false));
        assert!(!opened(Some(true), true));
    }
}
