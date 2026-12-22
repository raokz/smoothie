use std::collections::{BTreeMap, HashMap};
use std::future;

use serde_json::{Value, json};
use tokio::task::{AbortHandle, JoinSet};

use crate::hub::{ClientId, Hub};
use crate::mailbox::{Caller, CmdError};

const SLEEP: &str = "sleep";
const LID: &str = "lid";
const WHY_AT_MOST: usize = 120;
const HOLDS_AT_MOST: usize = 8;
const ICON_NAME_AT_MOST: usize = 64;

pub(crate) type HoldId = u64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum What {
    Sleep,
    SleepAndLid,
}

impl What {
    fn from_args(args: &Value) -> Option<What> {
        let words: Vec<&str> = args
            .as_array()?
            .iter()
            .map(Value::as_str)
            .collect::<Option<_>>()?;
        let lid = words.contains(&LID);
        let only_known = words.iter().all(|word| [SLEEP, LID].contains(word));
        (only_known && words.contains(&SLEEP)).then_some(if lid {
            What::SleepAndLid
        } else {
            What::Sleep
        })
    }

    const fn covers(self, what: What) -> bool {
        matches!((self, what), (What::SleepAndLid, _) | (_, What::Sleep))
    }

    fn words(self) -> Value {
        match self {
            What::Sleep => json!([SLEEP]),
            What::SleepAndLid => json!([SLEEP, LID]),
        }
    }
}

struct Hold {
    client: ClientId,
    what: What,
    why: String,
    icon: Option<String>,
}

fn icon_of(args: &Value) -> Result<Option<String>, ()> {
    let Some(icon) = args.get("icon") else {
        return Ok(None);
    };
    let name = icon.as_str().ok_or(())?;
    let theme_name = !name.is_empty()
        && name.len() <= ICON_NAME_AT_MOST
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    theme_name.then(|| Some(name.to_string())).ok_or(())
}

#[derive(Default)]
pub(crate) struct Inhibitors {
    holds: BTreeMap<HoldId, Hold>,
    last_id: HoldId,
    holders: JoinSet<HoldId>,
    watching: HashMap<HoldId, AbortHandle>,
}

impl Inhibitors {
    pub(crate) fn inhibit(
        &mut self,
        hub: &Hub,
        from: Caller,
        args: &Value,
    ) -> Result<Value, CmdError> {
        let usage = || {
            CmdError::bad_request(
                "what: [\"sleep\"] or [\"sleep\", \"lid\"]; why: what holds it, in a few words; icon (optional): a theme icon's name; id: one of your holds, to change it".into(),
            )
        };
        if from.is_core() {
            return Err(CmdError::denied(
                "a hold ends with its connection: ask from a client of your own".into(),
            ));
        }
        let what = args
            .get("what")
            .and_then(What::from_args)
            .ok_or_else(usage)?;
        let why = args
            .get("why")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|why| !why.is_empty())
            .ok_or_else(usage)?;
        let why: String = why.chars().take(WHY_AT_MOST).collect();
        let icon = icon_of(args).map_err(|()| usage())?;
        let id = match args.get("id") {
            None => self.added(
                hub,
                Hold {
                    client: from.client,
                    what,
                    why,
                    icon,
                },
            )?,
            Some(id) => {
                let id = id.as_u64().ok_or_else(usage)?;
                let hold = self.own(id, from)?;
                hold.what = what;
                hold.why = why;
                hold.icon = icon;
                id
            }
        };
        Ok(json!({ "id": id }))
    }

    pub(crate) fn release(&mut self, from: Caller, args: &Value) -> Result<Value, CmdError> {
        let id = args
            .get("id")
            .and_then(Value::as_u64)
            .ok_or_else(|| CmdError::bad_request("id: the hold power.inhibit gave".into()))?;
        self.own(id, from)?;
        self.dropped(id);
        Ok(json!({}))
    }

    fn added(&mut self, hub: &Hub, hold: Hold) -> Result<HoldId, CmdError> {
        let theirs = self
            .holds
            .values()
            .filter(|existing| existing.client == hold.client)
            .count();
        if theirs >= HOLDS_AT_MOST {
            return Err(CmdError::denied(format!(
                "at most {HOLDS_AT_MOST} holds at once: change one by its id"
            )));
        }
        self.last_id += 1;
        let id = self.last_id;
        let gone = hub.client_gone(hold.client);
        let watch = self.holders.spawn(async move {
            gone.await;
            id
        });
        self.watching.insert(id, watch);
        self.holds.insert(id, hold);
        Ok(id)
    }

    fn own(&mut self, id: HoldId, from: Caller) -> Result<&mut Hold, CmdError> {
        self.holds
            .get_mut(&id)
            .filter(|hold| hold.client == from.client)
            .ok_or_else(|| CmdError::not_found(format!("no hold {id} of yours")))
    }

    pub(crate) fn dropped(&mut self, id: HoldId) {
        self.holds.remove(&id);
        if let Some(watch) = self.watching.remove(&id) {
            watch.abort();
        }
    }

    pub(crate) async fn holder_gone(&mut self) -> HoldId {
        loop {
            match self.holders.join_next().await {
                Some(Ok(id)) => return id,
                Some(Err(_)) => {}
                None => future::pending().await,
            }
        }
    }

    pub(crate) fn holding(&self, what: What) -> bool {
        self.holds.values().any(|hold| hold.what.covers(what))
    }

    pub(crate) fn topic(&self) -> Value {
        let held: Vec<Value> = self
            .holds
            .iter()
            .map(|(id, hold)| {
                let mut shown = json!({"id": id, "what": hold.what.words(), "why": hold.why});
                if let Some(icon) = &hold.icon {
                    shown["icon"] = json!(icon);
                }
                shown
            })
            .collect();
        let lid = self.holding(What::SleepAndLid);
        json!({ "held": held, "lid": lid })
    }
}
