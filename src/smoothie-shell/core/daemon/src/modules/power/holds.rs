mod inhibitors;
mod sleep_due;

use std::mem;
use std::sync::{Arc, Mutex, PoisonError};

pub(crate) use inhibitors::{HoldId, Inhibitors, What};
pub(crate) use sleep_due::{Due, HOT_CELSIUS, Limits, Next, SleepDue};

#[derive(Default)]
pub(crate) struct Holds {
    pub inhibitors: Inhibitors,
    pub sleep: SleepDue,
}

#[derive(Clone, Default)]
pub(crate) struct KeptHolds(Arc<Mutex<Holds>>);

impl KeptHolds {
    pub(crate) fn taken(&self) -> Holds {
        mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub(crate) fn put_back(&self, holds: &mut Holds) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = mem::take(holds);
    }
}
