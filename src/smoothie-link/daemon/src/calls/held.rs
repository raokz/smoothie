use std::collections::HashMap;
use std::collections::HashSet;

use zbus::zvariant::OwnedValue;

use super::call::DeviceCall;
use super::call::Mic;
use super::call::Own;
use super::call::Phase;
use super::errand::Errand;
use super::hands_free::Here;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct View {
    pub(super) call: Option<DeviceCall>,
    pub(super) account: String,
    pub(super) own: Own,
}

impl View {
    pub(super) fn dict(&self) -> HashMap<String, OwnedValue> {
        self.call
            .as_ref()
            .map(|call| call.dict(self.own))
            .unwrap_or_default()
    }
}

struct Slot {
    call: DeviceCall,
    device_name: String,
    order: u64,
}

type SlotKey = (String, String);

#[derive(Default)]
pub(super) struct Held {
    slots: HashMap<SlotKey, Slot>,
    counter: u64,
}

impl Held {
    pub(super) fn heard(&mut self, device: &str, device_name: &str, call: DeviceCall) {
        self.counter += 1;
        let at = (device.to_owned(), call.key.clone());
        let call = call.keeping_clock_of(self.slots.get(&at).map(|slot| &slot.call));
        self.slots.insert(
            at,
            Slot {
                call,
                device_name: device_name.to_owned(),
                order: self.counter,
            },
        );
    }

    pub(super) fn ended(&mut self, device: &str, key: &str) {
        self.slots.remove(&(device.to_owned(), key.to_owned()));
    }

    pub(super) fn keep_only(&mut self, device: &str, keys: &HashSet<String>) {
        self.slots
            .retain(|(owner, key), _| owner != device || keys.contains(key));
    }

    pub(super) fn noted(&mut self, device: &str, key: &str, note: &'static str) {
        if let Some(slot) = self.slots.get_mut(&(device.to_owned(), key.to_owned())) {
            slot.call.note = Some(note);
        }
    }

    pub(super) fn drop_device(&mut self, device: &str) {
        self.slots.retain(|(owner, _), _| owner != device);
    }

    pub(super) fn keep_linked(&mut self, linked: &HashSet<String>) {
        self.slots.retain(|(device, _), _| linked.contains(device));
    }

    pub(super) fn shown(&self) -> Option<(&str, &DeviceCall, &str)> {
        self.slots
            .iter()
            .max_by_key(|(_, slot)| (slot.call.phase == Phase::Ringing, slot.order))
            .map(|((device, _), slot)| (device.as_str(), &slot.call, slot.device_name.as_str()))
    }

    pub(super) fn active_key(&self, device: &str) -> Option<String> {
        self.slots
            .iter()
            .filter(|((owner, _), slot)| owner == device && slot.call.phase == Phase::Active)
            .max_by_key(|(_, slot)| slot.order)
            .map(|((_, key), _)| key.clone())
    }

    pub(super) fn call(&self, device: &str, key: &str) -> Option<&DeviceCall> {
        self.slots
            .get(&(device.to_owned(), key.to_owned()))
            .map(|slot| &slot.call)
    }

    pub(super) fn has_key(&self, device: &str, key: &str) -> bool {
        self.slots
            .contains_key(&(device.to_owned(), key.to_owned()))
    }

    pub(super) fn has_call(&self, device: &str) -> bool {
        self.slots.keys().any(|(owner, _)| owner == device)
    }

    pub(super) fn has_one_call(&self, device: &str) -> bool {
        self.slots
            .keys()
            .filter(|(owner, _)| owner == device)
            .count()
            == 1
    }

    fn has_active(&self, device: &str) -> bool {
        self.slots
            .iter()
            .any(|((owner, _), slot)| owner == device && slot.call.phase == Phase::Active)
    }

    pub(super) fn view(&self, mine: &Mine, here: Option<&Here>) -> View {
        let Some((device, call, device_name)) = self.shown() else {
            return here.map_or_else(View::default, |here| View {
                call: Some(here.call.clone()),
                account: here.device_name.clone(),
                own: Own {
                    here: Some(Mic::of(here.muted)),
                    ..Own::default()
                },
            });
        };
        let here_now = here.filter(|here| here.device == device && here.key == call.key);
        let closing = mine.closing == Some((device, call.key.as_str()));
        let errand = mine
            .doing
            .as_ref()
            .filter(|doing| doing.device == device && doing.key == call.key)
            .map(|doing| doing.errand)
            .or_else(|| closing.then_some(Errand::End));
        let idle = here.is_none() && mine.doing.is_none() && errand.is_none();
        let ending = errand == Some(Errand::End);
        let ends_here = here.is_none() && (mine.doing.is_none() || ending);
        let ready = (mine.ready)(device);
        View {
            call: Some(here_now.map_or_else(|| call.clone(), |here| here.call.clone())),
            account: device_name.to_owned(),
            own: Own {
                answer: call.answer_shows(idle && ready && !self.has_active(device)),
                here: here_now.map(|here| Mic::of(here.muted)),
                errand,
                ends: ends_here && call.ends_hands_free(ready),
            },
        }
    }
}

pub(super) struct Mine<'a> {
    pub(super) ready: &'a dyn Fn(&str) -> bool,
    pub(super) doing: Option<Doing<'a>>,
    pub(super) closing: Option<(&'a str, &'a str)>,
}

pub(super) struct Doing<'a> {
    pub(super) errand: Errand,
    pub(super) device: &'a str,
    pub(super) key: &'a str,
}

#[cfg(test)]
mod tests;
