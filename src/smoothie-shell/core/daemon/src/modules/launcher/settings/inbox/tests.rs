use serde_json::Value;
use serde_json::json;

use super::things;
use crate::modules::launcher::live::Topics;
use crate::modules::launcher::row::Row;
use crate::modules::launcher::things::matches;
use crate::modules::launcher::things::parse;

fn inbox() -> Topics {
    let account = |name: &str, title: &str, word: &str| json!({"name": name, "title": title, "glyph": name, "word": word});
    let addable = |unit: &str, name: &str, another: bool| json!({"unit": unit, "name": name, "glyph": name, "another": another});
    let line = |view: &str, name: &str, unread: &str| json!({"view": view, "name": name, "unread": unread});
    let chat = |service: &str, id: &str, name: &str| json!({"service": service, "chat": id, "name": name, "unread": 1});
    let published = [
        (
            "inbox.accounts",
            json!({
                "installed": true,
                "accounts": [
                    account("WhatsApp", "WhatsApp", "Connected"),
                    account("WhatsApp2", "WhatsApp", "Connected"),
                    account("Slack", "Acme", "Connected"),
                    account("Gmail", "Gmail", "Needs signing in"),
                ],
                "addable": [
                    addable("whatsapp3", "WhatsApp", true),
                    addable("telegram", "Telegram", false),
                    addable("gmail2", "Gmail", true),
                    addable("slack2", "Slack", true),
                ],
            }),
        ),
        (
            "inbox.overview",
            json!({"views": [
                line("you", "For you", "4"),
                line("all", "All", ""),
                Value::Null,
                line("WhatsApp", "WhatsApp · +1 555 0100", "3"),
                line("WhatsApp2", "WhatsApp · +1 555 0199", ""),
                line("Slack", "Acme", "1"),
            ]}),
        ),
        (
            "inbox.recent",
            json!([chat("WhatsApp", "1@s", "Alice"), chat("Slack", "C1", "Bob")]),
        ),
    ];
    Topics(
        published
            .into_iter()
            .map(|(topic, value)| (topic.to_string(), value))
            .collect(),
    )
}

fn found(topics: &Topics, typed: &str) -> Vec<Row> {
    let words: Vec<String> = typed.split(' ').map(String::from).collect();
    let mut rows = matches(&things(topics), &parse(&words));
    rows.sort_by(|a, b| b.score.total_cmp(&a.score));
    rows
}

fn titles(rows: &[Row]) -> Vec<&str> {
    rows.iter().map(|row| row.title.as_str()).collect()
}

fn opens(row: &Row) -> Value {
    row.act.as_ref().unwrap().wire()["steps"][0]["args"].clone()
}

#[test]
fn an_app_name_lists_its_accounts_above_its_chats() {
    let rows = found(&inbox(), "whatsapp");
    assert_eq!(
        titles(&rows),
        [
            "WhatsApp · +1 555 0100",
            "WhatsApp · +1 555 0199",
            "Message Alice"
        ]
    );
    assert_eq!(rows[0].sub, "3 unread");
    assert_eq!(rows[1].sub, "");
    assert_eq!(
        opens(&rows[1]),
        json!({"panel": "messages", "args": ["WhatsApp2"]})
    );
}

#[test]
fn an_account_with_a_name_of_its_own_answers_to_its_app_too() {
    assert_eq!(titles(&found(&inbox(), "acme")), ["Acme"]);
    assert_eq!(titles(&found(&inbox(), "slack")), ["Acme", "Message Bob"]);
}

#[test]
fn naming_a_person_gives_their_chat_alone() {
    assert_eq!(
        titles(&found(&inbox(), "whatsapp alice")),
        ["Message Alice"]
    );
}

#[test]
fn an_account_that_is_not_connected_says_why_and_opens_the_accounts_page() {
    let rows = found(&inbox(), "gmail");
    assert_eq!(titles(&rows), ["Gmail"]);
    assert_eq!(rows[0].sub, "Needs signing in");
    assert_eq!(
        opens(&rows[0]),
        json!({"panel": "messages", "args": ["accounts"]})
    );
}

#[test]
fn an_app_without_an_account_is_offered_only_by_its_name() {
    let rows = found(&inbox(), "telegram");
    assert_eq!(titles(&rows), ["Connect Telegram"]);
    assert_eq!(
        opens(&rows[0]),
        json!({"panel": "messages", "args": ["accounts"]})
    );
    assert_eq!(
        titles(&found(&inbox(), "connect telegram")),
        ["Connect Telegram"]
    );
    assert!(found(&inbox(), "connect").is_empty());
}

#[test]
fn without_the_inbox_there_are_no_accounts() {
    assert!(things(&Topics::default()).is_empty());
}
