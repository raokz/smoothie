use serde_json::{Value, json};

use super::Reader;

const RING_SOUND: &str = "phone-incoming-call";

#[derive(Default)]
pub(super) struct Ringer {
    call: Option<String>,
    rings: bool,
}

impl Ringer {
    fn follow(&mut self, call: Option<String>) {
        self.call = call;
    }

    fn due(&self, quiet: bool) -> Option<bool> {
        let rings = self.call.is_some() && !quiet;
        (rings != self.rings).then_some(rings)
    }

    fn told(&mut self, rings: bool) {
        self.rings = rings;
    }
}

pub(super) fn ringing_of(call: &Value) -> Option<String> {
    let text = |key| call.get(key).and_then(Value::as_str).unwrap_or_default();
    let pressed_here = |key| call.get(key).and_then(Value::as_bool) == Some(true);
    (text("state") == "ringing" && !pressed_here("taking") && !pressed_here("ending"))
        .then(|| format!("{}|{}", text("service"), text("id")))
}

impl Reader {
    pub(super) fn ring_for(&mut self, ringing: Option<String>) {
        self.ringer.follow(ringing);
        self.ring_settled();
    }

    pub(super) fn ring_settled(&mut self) {
        let Some(rings) = self.ringer.due(self.pauses.dnd) else {
            return;
        };
        let event = if rings {
            json!(RING_SOUND)
        } else {
            Value::Null
        };
        if self
            .ctx
            .hub
            .tell("sounds", "sounds.ring", json!({"event": event}))
        {
            self.ringer.told(rings);
        } else {
            log::debug!("inbox: no sounds module to ring with");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settle(ringer: &mut Ringer, quiet: bool) -> Option<bool> {
        let due = ringer.due(quiet);
        if let Some(rings) = due {
            ringer.told(rings);
        }
        due
    }

    fn call(id: &str, state: &str) -> Value {
        json!({"on": true, "service": "Phone", "id": id, "state": state})
    }

    #[test]
    fn a_call_starts_the_ring_once_and_its_end_stops_it() {
        let mut ringer = Ringer::default();
        ringer.follow(ringing_of(&call("a", "ringing")));
        assert_eq!(settle(&mut ringer, false), Some(true));
        ringer.follow(ringing_of(&call("a", "ringing")));
        assert_eq!(settle(&mut ringer, false), None);
        ringer.follow(ringing_of(&call("a", "active")));
        assert_eq!(settle(&mut ringer, false), Some(false));
        ringer.follow(ringing_of(&json!({"on": false})));
        assert_eq!(settle(&mut ringer, false), None);
    }

    #[test]
    fn a_ring_nobody_took_is_due_again() {
        let mut ringer = Ringer::default();
        ringer.follow(ringing_of(&call("a", "ringing")));
        assert_eq!(ringer.due(false), Some(true));
        assert_eq!(ringer.due(false), Some(true));
        ringer.told(true);
        assert_eq!(ringer.due(false), None);
    }

    #[test]
    fn another_call_ringing_meanwhile_keeps_the_one_ring() {
        let mut ringer = Ringer::default();
        ringer.follow(ringing_of(&call("a", "ringing")));
        assert_eq!(settle(&mut ringer, false), Some(true));
        ringer.follow(ringing_of(&call("b", "ringing")));
        assert_eq!(settle(&mut ringer, false), None);
    }

    #[test]
    fn a_call_being_answered_here_no_longer_rings() {
        let mut taking = call("a", "ringing");
        taking["taking"] = json!(true);
        assert_eq!(ringing_of(&taking), None);
        let mut ringer = Ringer::default();
        ringer.follow(ringing_of(&call("a", "ringing")));
        assert_eq!(settle(&mut ringer, false), Some(true));
        ringer.follow(ringing_of(&taking));
        assert_eq!(settle(&mut ringer, false), Some(false));
    }

    #[test]
    fn a_call_being_declined_here_no_longer_rings() {
        let mut ending = call("a", "ringing");
        ending["ending"] = json!(true);
        assert_eq!(ringing_of(&ending), None);
    }

    #[test]
    fn do_not_disturb_silences_a_ring_and_its_end_brings_it_back() {
        let mut ringer = Ringer::default();
        ringer.follow(ringing_of(&call("a", "ringing")));
        assert_eq!(settle(&mut ringer, true), None);
        assert_eq!(settle(&mut ringer, false), Some(true));
        assert_eq!(settle(&mut ringer, true), Some(false));
    }
}
