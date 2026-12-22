use serde_json::{Value, json};

pub(super) const ANSWERED: &str = "drivers.note_answered";
pub(super) const KEEP: &str = "keep";
pub(super) const GO_BACK: &str = "back";
pub(super) const KEY: &str = "smoothie-drivers-trial";
pub(super) const BODY_CLICK: &str = "default";
pub(super) const OPEN: &str = "open";
const OFFER_KEY_PREFIX: &str = "smoothie-drivers-offer-";
const OFFER_BODY: &str = "Settings > Drivers can install it.";
const OPEN_LABEL: &str = "Open";
const APP: &str = "Settings";
const ICON: &str = "com.smoothielinux.settings";
const CRITICAL_URGENCY: i64 = 2;

#[must_use]
pub(super) fn trial_note(bound: bool) -> Value {
    let (summary, body, actions) = if bound {
        (
            "Trying NVIDIA's driver. Keep it?",
            "Keep it if everything looks right. Otherwise go back to the built-in driver.",
            json!([[KEEP, "Keep"], [GO_BACK, "Go back"]]),
        )
    } else {
        (
            "NVIDIA's driver didn't start",
            "The built-in driver is still in use. Go back to remove NVIDIA's driver.",
            json!([[GO_BACK, "Go back"]]),
        )
    };
    json!({
        "app": APP,
        "summary": summary,
        "body": body,
        "icon": ICON,
        "key": KEY,
        "urgency": CRITICAL_URGENCY,
        "actions": actions,
        "answer_to": ANSWERED,
    })
}

#[must_use]
pub(super) fn offer_note(device_id: &str, device_name: &str) -> Value {
    json!({
        "app": APP,
        "summary": format!("A driver is available for your {device_name}"),
        "body": OFFER_BODY,
        "icon": ICON,
        "key": format!("{OFFER_KEY_PREFIX}{device_id}"),
        "actions": [[BODY_CLICK, OPEN_LABEL], [OPEN, OPEN_LABEL]],
        "answer_to": ANSWERED,
    })
}

#[must_use]
pub(super) fn answer(args: &Value) -> Option<&str> {
    args.get("key").and_then(Value::as_str)
}
