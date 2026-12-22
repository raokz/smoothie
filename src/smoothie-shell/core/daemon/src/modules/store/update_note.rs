use serde_json::{Value, json};

use super::APP_ID;
use crate::mailbox::{Cmd, CmdError};
use crate::module::Ctx;

pub(super) const WAITING: &str = "store.update_waiting";
pub(super) const DONE: &str = "store.update_done";
pub(super) const ANSWERED: &str = "store.update_answered";
pub(super) const PAGE: &str = "installed";
const APP: &str = "Software Update";
const KEY: &str = "store:update";
const SUMMARY: &str = "A Smoothie update is ready";
const URGENT_SUMMARY: &str = "An important Smoothie update is ready";
const FIRMWARE_SUMMARY: &str = "A firmware update is ready";
const URGENT_FIRMWARE_SUMMARY: &str = "An important firmware update is ready";
const BODY: &str = "Open the Store to install it.";
const OPEN_ACTION: &str = "default";
const OPEN_LABEL: &str = "Open Store";

pub(super) fn post(ctx: &Ctx, cmd: Cmd) {
    if let Err(refusal) = ctx.acting() {
        return cmd.reply.err(refusal);
    }
    let summary = summary_of(&cmd.args);
    answered_by_notify(
        ctx,
        cmd,
        "notify.post",
        json!({"app": APP, "summary": summary, "body": BODY, "icon": APP_ID, "key": KEY,
               "actions": [[OPEN_ACTION, OPEN_LABEL]], "answer_to": ANSWERED}),
    );
}

fn summary_of(args: &Value) -> &'static str {
    match (args["urgent"] == true, args["firmware_only"] == true) {
        (false, false) => SUMMARY,
        (true, false) => URGENT_SUMMARY,
        (false, true) => FIRMWARE_SUMMARY,
        (true, true) => URGENT_FIRMWARE_SUMMARY,
    }
}

pub(super) fn withdraw(ctx: &Ctx, cmd: Cmd) {
    if let Err(refusal) = ctx.acting() {
        return cmd.reply.err(refusal);
    }
    answered_by_notify(ctx, cmd, "notify.withdraw", json!({ "key": KEY }));
}

fn answered_by_notify(ctx: &Ctx, cmd: Cmd, verb: &str, args: Value) {
    let asked = ctx.hub.ask(verb, args);
    ctx.spawn(async move {
        let answer = asked
            .await
            .unwrap_or_else(|_| Err(CmdError::unavailable("notify gave no answer".to_string())));
        cmd.reply.send(answer.map(|_| json!({})));
    });
}
