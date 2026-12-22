use serde::de::DeserializeOwned;
use smoothie_install_proto::Check;
use smoothie_install_proto::ErrorCode;
use smoothie_install_proto::FailureReason;
use smoothie_install_proto::Phase;
use smoothie_install_proto::Step;

use super::PrivateWords;
use crate::steps::target::system_files::iwd_network_stem;

const USER: &str = "<user>";
const NAME: &str = "<name>";
const HOST: &str = "<host>";
const WIFI: &str = "<wifi>";
const MAC: &str = "<mac>";
const IP: &str = "<ip>";
const HOME: &str = "/home/";
const HOME_OF_USER: &str = "/home/<user>";
const ENGINE_WORDS: [&str; 1] = ["smoothie"];
const MAC_TEXT_BYTES: usize = 17;
const MAC_SEPARATOR_EVERY: usize = 3;
const IPV4_GROUPS: usize = 4;
const IPV4_GROUP_DIGITS: usize = 3;
const IPV4_GROUP_MAX: u16 = 255;
const DECIMAL: u16 = 10;

pub(super) struct Redaction {
    words: Vec<(String, &'static str)>,
}

impl Redaction {
    pub(super) fn new(private: &PrivateWords) -> Self {
        let named = [
            (&private.full_names, NAME),
            (&private.users, USER),
            (&private.hosts, HOST),
        ];
        let wifi_files = private
            .wifi
            .iter()
            .map(|ssid| (iwd_network_stem(ssid), WIFI));
        let named = named
            .into_iter()
            .flat_map(|(words, placeholder)| {
                words.iter().map(move |word| (word.clone(), placeholder))
            })
            .chain(private.wifi.iter().map(|ssid| (ssid.clone(), WIFI)))
            .chain(wifi_files);
        let mut words: Vec<(String, &'static str)> = named
            .map(|(word, placeholder)| (word.trim().to_owned(), placeholder))
            .filter(|(word, _)| !word.is_empty() && !is_engine_word(word))
            .collect();
        words.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.cmp(b)));
        words.dedup();
        Self { words }
    }

    pub(super) fn redact(&self, text: &str) -> String {
        let named = self
            .words
            .iter()
            .fold(text.to_owned(), |text, (word, placeholder)| {
                replace_word(&text, word, placeholder)
            });
        let macs = replace_matches(&named, mac_at, MAC);
        let ips = replace_matches(&macs, ipv4_at, IP);
        replace_matches(&ips, home_at, HOME_OF_USER)
    }
}

fn is_engine_word(word: &str) -> bool {
    ENGINE_WORDS
        .iter()
        .any(|engine| engine.eq_ignore_ascii_case(word))
}

fn replace_word(text: &str, word: &str, placeholder: &str) -> String {
    let mut redacted = String::with_capacity(text.len());
    let mut copied_to = 0;
    for (start, _) in text.match_indices(word) {
        let end = start + word.len();
        let before = text[..start].chars().next_back();
        let after = text[end..].chars().next();
        if continues_word(before) || continues_word(after) {
            continue;
        }
        if (joins_word(before) || joins_word(after)) && is_wire_word(joined_token(text, start, end))
        {
            continue;
        }
        redacted.push_str(&text[copied_to..start]);
        redacted.push_str(placeholder);
        copied_to = end;
    }
    redacted.push_str(&text[copied_to..]);
    redacted
}

fn continues_word(neighbour: Option<char>) -> bool {
    neighbour.is_some_and(char::is_alphanumeric)
}

fn joins_word(neighbour: Option<char>) -> bool {
    neighbour == Some('_')
}

fn in_token(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

fn joined_token(text: &str, start: usize, end: usize) -> &str {
    let from = text[..start]
        .char_indices()
        .rev()
        .take_while(|(_, character)| in_token(*character))
        .last()
        .map_or(start, |(at, _)| at);
    let to = text[end..]
        .char_indices()
        .find(|(_, character)| !in_token(*character))
        .map_or(text.len(), |(at, _)| end + at);
    &text[from..to]
}

fn is_wire_word(token: &str) -> bool {
    names::<Step>(token)
        || names::<Phase>(token)
        || names::<ErrorCode>(token)
        || names::<FailureReason>(token)
        || names::<Check>(token)
}

fn names<T: DeserializeOwned>(token: &str) -> bool {
    serde_json::from_value::<T>(serde_json::Value::String(token.to_owned())).is_ok()
}

fn replace_matches(
    text: &str,
    length_at: fn(&[u8], usize) -> Option<usize>,
    placeholder: &str,
) -> String {
    let bytes = text.as_bytes();
    let mut redacted = String::with_capacity(text.len());
    let mut copied_to = 0;
    let mut at = 0;
    while at < bytes.len() {
        match length_at(bytes, at) {
            Some(length) => {
                redacted.push_str(&text[copied_to..at]);
                redacted.push_str(placeholder);
                at += length;
                copied_to = at;
            }
            None => at += 1,
        }
    }
    redacted.push_str(&text[copied_to..]);
    redacted
}

fn mac_at(bytes: &[u8], start: usize) -> Option<usize> {
    let joins = |byte: &u8| byte.is_ascii_hexdigit() || *byte == b':';
    if start > 0 && joins(&bytes[start - 1]) {
        return None;
    }
    let candidate = bytes.get(start..start + MAC_TEXT_BYTES)?;
    let shaped = candidate.iter().enumerate().all(|(index, byte)| {
        if index % MAC_SEPARATOR_EVERY == MAC_SEPARATOR_EVERY - 1 {
            *byte == b':'
        } else {
            byte.is_ascii_hexdigit()
        }
    });
    let ends = bytes
        .get(start + MAC_TEXT_BYTES)
        .is_none_or(|byte| !joins(byte));
    (shaped && ends).then_some(MAC_TEXT_BYTES)
}

fn ipv4_at(bytes: &[u8], start: usize) -> Option<usize> {
    if start > 0 && (bytes[start - 1].is_ascii_digit() || bytes[start - 1] == b'.') {
        return None;
    }
    let mut at = start;
    for group in 0..IPV4_GROUPS {
        if group > 0 {
            if bytes.get(at) != Some(&b'.') {
                return None;
            }
            at += 1;
        }
        let digits = bytes[at..]
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        if digits == 0 || digits > IPV4_GROUP_DIGITS {
            return None;
        }
        let value = bytes[at..at + digits]
            .iter()
            .fold(0, |value, digit| value * DECIMAL + u16::from(digit - b'0'));
        if value > IPV4_GROUP_MAX {
            return None;
        }
        at += digits;
    }
    let continues = match bytes.get(at) {
        Some(b'.') => bytes.get(at + 1).is_some_and(u8::is_ascii_digit),
        Some(byte) => byte.is_ascii_digit(),
        None => false,
    };
    (!continues).then_some(at - start)
}

fn home_at(bytes: &[u8], start: usize) -> Option<usize> {
    let rest = bytes.get(start..)?;
    let folder = rest.strip_prefix(HOME.as_bytes())?;
    let name = folder
        .iter()
        .take_while(|byte| **byte != b'/' && !byte.is_ascii_whitespace())
        .count();
    (name > 0).then_some(HOME.len() + name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alice() -> Redaction {
        Redaction::new(&PrivateWords {
            users: words(&["alice"]),
            full_names: words(&["Alice Example"]),
            hosts: words(&["alice-laptop", "alice-old"]),
            wifi: words(&["Cafe Corner", "Café"]),
        })
    }

    fn words(list: &[&str]) -> std::collections::BTreeSet<String> {
        list.iter().map(|word| (*word).to_owned()).collect()
    }

    #[test]
    fn every_name_the_install_was_given_is_hidden() {
        assert_eq!(
            alice().redact("mkfs -L alice-old then -L alice-laptop"),
            "mkfs -L <host> then -L <host>"
        );
    }

    #[test]
    fn a_name_inside_an_engine_wire_name_is_left_alone() {
        let redaction = Redaction::new(&PrivateWords {
            users: ["machine".to_owned()].into(),
            hosts: ["tool".to_owned()].into(),
            ..PrivateWords::default()
        });
        assert_eq!(
            redaction.redact("failed: machine_packages tool_failed by machine"),
            "failed: machine_packages tool_failed by <user>"
        );
    }

    #[test]
    fn a_name_joined_to_other_text_by_an_underscore_is_hidden() {
        assert_eq!(
            alice().redact("Cafe Corner_5G and alice_rsa"),
            "<wifi>_5G and <user>_rsa"
        );
    }

    #[test]
    fn a_wifi_profile_named_in_hex_names_no_network() {
        assert_eq!(
            alice().redact("reading /var/lib/iwd/=436166c3a9.psk"),
            "reading /var/lib/iwd/<wifi>.psk"
        );
    }

    #[test]
    fn names_the_install_holds_become_placeholders() {
        let line = "useradd -m -c Alice Example alice on alice-laptop via Cafe Corner";
        assert_eq!(
            alice().redact(line),
            "useradd -m -c <name> <user> on <host> via <wifi>"
        );
    }

    #[test]
    fn a_name_inside_a_longer_word_is_left_alone() {
        assert_eq!(
            alice().redact("malice aliced alice."),
            "malice aliced <user>."
        );
    }

    #[test]
    fn the_engines_own_word_is_never_taken_for_a_name() {
        let redaction = Redaction::new(&PrivateWords {
            hosts: ["smoothie".to_owned()].into(),
            ..PrivateWords::default()
        });
        assert_eq!(
            redaction.redact("smoothie-root on smoothie"),
            "smoothie-root on smoothie"
        );
    }

    #[test]
    fn mac_addresses_become_a_placeholder() {
        let redaction = Redaction::new(&PrivateWords::default());
        assert_eq!(
            redaction.redact("wlan0 a4:5e:60:C1:0b:ff up, 12:34:56 a4:5e:60:c1:0b:ff:00"),
            "wlan0 <mac> up, 12:34:56 a4:5e:60:c1:0b:ff:00"
        );
    }

    #[test]
    fn ipv4_addresses_become_a_placeholder() {
        let redaction = Redaction::new(&PrivateWords::default());
        assert_eq!(
            redaction
                .redact("from 192.168.1.20. to 10.0.0.1:53, not 1.2.3.4.5 or 300.1.1.1 or 6.12.1"),
            "from <ip>. to <ip>:53, not 1.2.3.4.5 or 300.1.1.1 or 6.12.1"
        );
    }

    #[test]
    fn a_home_folder_names_no_one() {
        let redaction = Redaction::new(&PrivateWords::default());
        assert_eq!(
            redaction.redact("cp /home/bob/.zshrc /home/ /home/carol"),
            "cp /home/<user>/.zshrc /home/ /home/<user>"
        );
    }

    #[test]
    fn text_beyond_ascii_survives() {
        assert_eq!(alice().redact("Zoë · alice · 名前"), "Zoë · <user> · 名前");
    }
}
