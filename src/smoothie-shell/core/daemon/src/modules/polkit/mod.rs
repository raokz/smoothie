mod agent;
mod helper;
mod registration;
mod request;
mod requests;
mod serving;
mod talk;

use serde_json::json;
use smoothie_core_proto::Kind;

use crate::module::{BoxFuture, Ctx, Module};
use crate::options::Profile;
use helper::HelperPlace;
use serving::{Serving, TOPIC};

pub struct Polkit;

impl Module for Polkit {
    fn id(&self) -> &'static str {
        "polkit"
    }

    fn topics(&self) -> Vec<(String, Kind)> {
        vec![(TOPIC.into(), Kind::State)]
    }

    fn run(&self, ctx: Ctx) -> BoxFuture {
        Box::pin(async move {
            if !ctx.opts.may_act(ctx.id) {
                return ctx
                    .observe_only(TOPIC, json!({"agent": "observing", "why": null}))
                    .await;
            }
            let helper = match HelperPlace::stand_in() {
                Some(stand_in) => stand_in,
                None if ctx.opts.profile == Profile::Test => {
                    anyhow::bail!("a test core never runs PAM: give it SMOOTHIE_POLKIT_HELPER")
                }
                None => HelperPlace::system(),
            };
            Serving::start(ctx, helper).await?.run().await
        })
    }
}
