mod bus;
mod center;
mod code;
mod commands;
mod dnd_file;
mod hooked;
mod markup;
pub mod note;
mod note_ids;
mod picture;
mod quiet;
mod row;
mod runner;
#[cfg(test)]
mod tests;
mod toasts;

use smoothie_core_proto::Kind;

use crate::hooks::Hooks;
use crate::module::{BoxFuture, Ctx, Module};
use runner::Runner;

pub struct Notify(pub Hooks);

impl Module for Notify {
    fn id(&self) -> &'static str {
        "notify"
    }

    fn topics(&self) -> Vec<(String, Kind)> {
        vec![
            ("notify.list".into(), Kind::List),
            ("notify.toasts".into(), Kind::List),
            ("notify".into(), Kind::State),
        ]
    }

    fn run(&self, ctx: Ctx) -> BoxFuture {
        let hooks = self.0.clone();
        Box::pin(async move { Runner::start(ctx, hooks).await?.run().await })
    }
}
