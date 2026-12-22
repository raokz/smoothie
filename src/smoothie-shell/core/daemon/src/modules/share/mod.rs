mod asking_app;
mod offer;
mod picking;
mod screens;
mod serving;
mod workspaces;

#[cfg(test)]
mod tests;

use std::time::Duration;

use serde_json::Value;

use crate::module::{BoxFuture, Ctx, DEFAULT_COMMAND_TIMEOUT, Module};
use serving::{PICK, Serving};

pub struct Share;

impl Module for Share {
    fn id(&self) -> &'static str {
        "share"
    }

    fn timeout(&self, verb: &str) -> Option<Duration> {
        (verb != PICK).then_some(DEFAULT_COMMAND_TIMEOUT)
    }

    fn latest_key(&self, _verb: &str, _args: &Value) -> Option<String> {
        None
    }

    fn run(&self, ctx: Ctx) -> BoxFuture {
        Box::pin(async move {
            if !ctx.opts.may_act(ctx.id) {
                return ctx.refuse_every_command().await;
            }
            Serving::new(ctx).run().await
        })
    }
}
