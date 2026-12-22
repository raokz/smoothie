use super::note::NoteAction;

pub(crate) fn not_connected(device_name: &str) -> String {
    format!("{device_name} isn't connected")
}

pub(crate) fn no_answer(device_name: &str) -> String {
    format!("{device_name} didn't answer")
}

pub(crate) fn continue_on(device_name: &str) -> String {
    format!("Continue on {device_name}")
}

pub(crate) fn unlock_to_continue(device_name: &str) -> String {
    format!("Unlock {device_name} to continue")
}

pub(crate) fn not_pressed(action: &NoteAction) -> String {
    if action.is_tap() {
        return "Click the notification again once it's connected.".to_owned();
    }
    format!(
        "\u{201c}{}\u{201d} wasn't pressed. Try again once it's connected.",
        action.label
    )
}

pub(crate) fn maybe_not_pressed(action: &NoteAction) -> String {
    if action.is_tap() {
        return "Click the notification again to open it.".to_owned();
    }
    format!(
        "\u{201c}{}\u{201d} may not have been pressed.",
        action.label
    )
}

pub(crate) fn only_on_device(action: &NoteAction, app: Option<&str>) -> String {
    let what = if action.is_tap() {
        "This notification".to_owned()
    } else {
        format!("\u{201c}{}\u{201d}", action.label)
    };
    app.map_or_else(
        || format!("{what} opens there."),
        |app| format!("{what} opens in {app} there."),
    )
}
