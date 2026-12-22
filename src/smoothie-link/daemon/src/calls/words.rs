pub(super) const SOUND_STAYED_NOTE: &str = "The call's sound stayed on the phone";
pub(super) const ENDED_FIRST_NOTE: &str = "The call ended before it was answered";
pub(super) const TAKING: &str = "The call is being answered here";
pub(super) const NO_CALL: &str = "There is no call to hang up";
pub(super) const ONLY_ON_PHONE_NOTE: &str = "Answer on your phone";
pub(super) const ANSWERED_ON_PHONE_NOTE: &str = "The call was answered on the phone";
pub(super) const SOUND_MOVED_NOTE: &str = "The call's sound moved to the phone";
pub(super) const NO_LINK_NOTE: &str = "The phone couldn't be reached over Bluetooth";
pub(super) const OPEN_HERE_NOTE: &str =
    "Turn on Open notifications here on the phone to decline from here";
pub(super) const UNSUPPORTED_NOTE: &str = "The phone can't decline from the laptop";
pub(super) const PHONE_CALLS_NOTE: &str =
    "Allow Smoothie Link to answer and end calls on the phone, then try again";
pub(super) const NOT_PRESSED_NOTE: &str = "The phone didn't take the press";
pub(super) const NO_ANSWER_NOTE: &str = "The phone didn't answer in time";
pub(super) const NOT_MUTED: &str = "The microphone couldn't be muted";

pub(super) fn open_here(device_name: &str) -> String {
    format!("Turn on Open notifications here on {device_name} to decline from this laptop")
}

pub(super) fn unsupported(device_name: &str) -> String {
    format!("{device_name} can't be declined from this laptop")
}

pub(super) fn phone_calls(device_name: &str) -> String {
    format!("Allow Smoothie Link on {device_name} to answer and end calls from this laptop")
}

pub(super) fn not_pressed(device_name: &str) -> String {
    format!("{device_name} couldn't press that")
}

pub(super) fn no_answer(device_name: &str) -> String {
    format!("{device_name} didn't answer")
}

pub(super) fn maybe_not_pressed(what: &str) -> String {
    let button = match what {
        "decline" => "Decline",
        _ => "Hang up",
    };
    format!("\u{201c}{button}\u{201d} may not have been pressed.")
}

pub(super) fn not_hung_up(device_name: &str) -> String {
    format!("The call with {device_name} couldn't be hung up from here")
}
