use crate::device::Bus;

const ID_GAP: char = '-';
const URL_START: &str = "https://";
const PACKAGE_NAME_PUNCTUATION: &[u8] = b"@._+-";
const MODULE_NAME_PUNCTUATION: &[u8] = b"_-";
const VERSION_PUNCTUATION: &[u8] = b".:_+~-";

pub(crate) struct Shape {
    pub(crate) fits: fn(&str) -> bool,
    pub(crate) described: &'static str,
}

pub(crate) const LOWERCASE_ID: Shape = Shape {
    fits: is_lowercase_id,
    described: "lowercase letters and digits, words joined by `-`",
};

pub(crate) const SHOWN_NAME: Shape = Shape {
    fits: is_shown_name,
    described: "a name with no space at either end",
};

pub(crate) const PACKAGE_NAMES: Shape = Shape {
    fits: is_package_name,
    described: "a list of one or more package names",
};

pub(crate) const HTTPS_ADDRESS: Shape = Shape {
    fits: is_https_address,
    described: "an https:// address",
};

pub(crate) const MODULE_NAME: Shape = Shape {
    fits: is_module_name,
    described: "a kernel driver name such as uvcvideo",
};

pub(crate) const VERSION: Shape = Shape {
    fits: is_version,
    described: "a package version such as 1.96.0",
};

pub(crate) const WORD: &str = "a word in quotes";

pub(crate) fn device_ids(bus: Bus) -> &'static str {
    match bus {
        Bus::Usb | Bus::Pci => "a list of lowercase vvvv:pppp ids",
        Bus::Acpi => "a list of ACPI hardware ids such as OVTI02E1",
    }
}

fn is_lowercase_id(text: &str) -> bool {
    text.starts_with(|first: char| first.is_ascii_lowercase())
        && text.split(ID_GAP).all(|word| {
            !word.is_empty()
                && word
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        })
}

fn is_shown_name(text: &str) -> bool {
    !text.is_empty() && text.trim() == text
}

fn is_package_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with(['-', '.'])
        && name.bytes().all(|byte| {
            byte.is_ascii_lowercase()
                || byte.is_ascii_digit()
                || PACKAGE_NAME_PUNCTUATION.contains(&byte)
        })
}

fn is_https_address(text: &str) -> bool {
    text.strip_prefix(URL_START)
        .is_some_and(|rest| !rest.is_empty() && !rest.contains(char::is_whitespace))
}

fn is_module_name(name: &str) -> bool {
    name.starts_with(|first: char| first.is_ascii_lowercase())
        && name.bytes().all(|byte| {
            byte.is_ascii_lowercase()
                || byte.is_ascii_digit()
                || MODULE_NAME_PUNCTUATION.contains(&byte)
        })
}

fn is_version(version: &str) -> bool {
    version.starts_with(|first: char| first.is_ascii_digit())
        && version
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || VERSION_PUNCTUATION.contains(&byte))
}
