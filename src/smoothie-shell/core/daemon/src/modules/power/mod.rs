mod apply;
mod awake;
mod boost;
mod daemon;
mod events;
#[cfg(test)]
mod goldens;
mod holds;
mod info;
mod input_use;
mod profile;
mod reading;
mod render;
mod sleep_culprit;
mod sys;
mod view;
mod watch;
mod watcher;

use smoothie_core_proto::Kind;

use crate::module::{BoxFuture, Ctx, Module};
#[cfg(test)]
use reading::{Want, read_all};
#[cfg(test)]
use render::{PanelMemory, Rendered, render};
use watcher::Watcher;

const PANEL: &str = "power";

#[derive(Default)]
pub struct Power(holds::KeptHolds);

impl Module for Power {
    fn id(&self) -> &'static str {
        "power"
    }

    fn topics(&self) -> Vec<(String, Kind)> {
        vec![
            ("power.battery".into(), Kind::State),
            ("power.mode".into(), Kind::State),
            ("power.limit".into(), Kind::State),
            ("power.firmware".into(), Kind::List),
            ("power.details".into(), Kind::State),
            ("power.cpu".into(), Kind::State),
            ("power.awake".into(), Kind::State),
            ("power.inhibitors".into(), Kind::State),
        ]
    }

    fn run(&self, ctx: Ctx) -> BoxFuture {
        let kept = self.0.clone();
        Box::pin(async move { Watcher::new(ctx, kept).run().await })
    }
}
