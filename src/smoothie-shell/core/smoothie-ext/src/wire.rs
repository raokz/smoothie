use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Pass,
    Cancel,
    Wait,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub code: String,
    pub msg: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ToExtension {
    Call { id: u64, op: String, args: Value },
    Hook { id: u64, hook: String, event: Value },
    Tell { body: Value },
    Topic { topic: String, value: Value },
    Done { id: u64, body: Value },
    Failed { id: u64, code: String, msg: String },
}

#[derive(Clone, Debug, PartialEq)]
pub enum FromExtension {
    Note { id: u64, body: Value },
    Done { id: u64, body: Value },
    Failed { id: u64, code: String, msg: String },
    Call { id: u64, op: String, args: Value },
    Publish { topic: String, value: Value },
}

impl Answer {
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Answer::Pass => "pass",
            Answer::Cancel => "cancel",
            Answer::Wait => "wait",
        }
    }

    #[must_use]
    pub fn from_word(body: &Value) -> Option<Answer> {
        match body.as_str()? {
            "pass" => Some(Answer::Pass),
            "cancel" => Some(Answer::Cancel),
            "wait" => Some(Answer::Wait),
            _ => None,
        }
    }
}

impl Failure {
    #[must_use]
    pub fn new(code: &str, msg: impl Into<String>) -> Failure {
        Failure {
            code: code.to_string(),
            msg: msg.into(),
        }
    }
}

impl ToExtension {
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        line(&match self {
            ToExtension::Call { id, op, args } => json!({"id": id, "op": op, "args": args}),
            ToExtension::Hook { id, hook, event } => {
                json!({"id": id, "hook": hook, "event": event})
            }
            ToExtension::Tell { body } => json!({"tell": body}),
            ToExtension::Topic { topic, value } => json!({"topic": topic, "value": value}),
            ToExtension::Done { id, body } => json!({"id": id, "done": body}),
            ToExtension::Failed { id, code, msg } => {
                json!({"id": id, "failed": {"code": code, "msg": msg}})
            }
        })
    }

    #[must_use]
    pub fn decode(bytes: &[u8]) -> Option<ToExtension> {
        let mut message = serde_json::from_slice::<Value>(bytes).ok()?;
        if let Some(body) = message.get_mut("tell") {
            return Some(ToExtension::Tell { body: body.take() });
        }
        if let Some(topic) = message.get("topic").and_then(Value::as_str) {
            return Some(ToExtension::Topic {
                topic: topic.to_string(),
                value: message.get_mut("value").map_or(Value::Null, Value::take),
            });
        }
        let id = message.get("id").and_then(Value::as_u64)?;
        if let Some(hook) = message.get("hook").and_then(Value::as_str) {
            return Some(ToExtension::Hook {
                id,
                hook: hook.to_string(),
                event: message.get_mut("event").map_or(Value::Null, Value::take),
            });
        }
        if let Some(body) = message.get_mut("done") {
            return Some(ToExtension::Done {
                id,
                body: body.take(),
            });
        }
        if let Some(failed) = message.get("failed") {
            return Some(ToExtension::Failed {
                id,
                code: text(failed, "code"),
                msg: text(failed, "msg"),
            });
        }
        Some(ToExtension::Call {
            id,
            op: message.get("op").and_then(Value::as_str)?.to_string(),
            args: message.get_mut("args").map_or(Value::Null, Value::take),
        })
    }
}

impl FromExtension {
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        line(&match self {
            FromExtension::Note { id, body } => json!({"id": id, "note": body}),
            FromExtension::Done { id, body } => json!({"id": id, "done": body}),
            FromExtension::Failed { id, code, msg } => {
                json!({"id": id, "failed": {"code": code, "msg": msg}})
            }
            FromExtension::Call { id, op, args } => json!({"id": id, "op": op, "args": args}),
            FromExtension::Publish { topic, value } => json!({"publish": topic, "value": value}),
        })
    }

    #[must_use]
    pub fn decode(bytes: &[u8]) -> Option<FromExtension> {
        let mut message = serde_json::from_slice::<Value>(bytes).ok()?;
        if let Some(topic) = message.get("publish").and_then(Value::as_str) {
            return Some(FromExtension::Publish {
                topic: topic.to_string(),
                value: message.get_mut("value").map_or(Value::Null, Value::take),
            });
        }
        let id = message.get("id").and_then(Value::as_u64)?;
        if let Some(body) = message.get_mut("note") {
            return Some(FromExtension::Note {
                id,
                body: body.take(),
            });
        }
        if let Some(body) = message.get_mut("done") {
            return Some(FromExtension::Done {
                id,
                body: body.take(),
            });
        }
        if let Some(failed) = message.get("failed") {
            return Some(FromExtension::Failed {
                id,
                code: text(failed, "code"),
                msg: text(failed, "msg"),
            });
        }
        Some(FromExtension::Call {
            id,
            op: message.get("op").and_then(Value::as_str)?.to_string(),
            args: message.get_mut("args").map_or(Value::Null, Value::take),
        })
    }
}

fn line(message: &Value) -> Vec<u8> {
    let mut line = serde_json::to_vec(message).expect("a JSON value always serializes");
    line.push(b'\n');
    line
}

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_to_an_extension_round_trips() {
        for message in [
            ToExtension::Call {
                id: 1,
                op: "jump".into(),
                args: json!({"id": "a"}),
            },
            ToExtension::Hook {
                id: 4,
                hook: "notify.incoming".into(),
                event: json!({"app": "code"}),
            },
            ToExtension::Tell {
                body: json!({"shown": ["panel"]}),
            },
            ToExtension::Topic {
                topic: "focus".into(),
                value: json!({"class": "code"}),
            },
            ToExtension::Done {
                id: 2,
                body: json!({"ok": true}),
            },
            ToExtension::Failed {
                id: 3,
                code: "denied".into(),
                msg: "no".into(),
            },
        ] {
            assert_eq!(ToExtension::decode(&message.encode()), Some(message));
        }
    }

    #[test]
    fn every_line_from_an_extension_round_trips() {
        for message in [
            FromExtension::Note {
                id: 1,
                body: json!({"step": 1}),
            },
            FromExtension::Done {
                id: 1,
                body: Value::Null,
            },
            FromExtension::Failed {
                id: 2,
                code: "failed".into(),
                msg: "no".into(),
            },
            FromExtension::Call {
                id: 3,
                op: "windows.focus".into(),
                args: json!({"address": "0x1"}),
            },
            FromExtension::Publish {
                topic: "sessions".into(),
                value: json!([{"id": "a"}]),
            },
        ] {
            assert_eq!(FromExtension::decode(&message.encode()), Some(message));
        }
    }

    #[test]
    fn a_hook_answer_is_one_of_three_words() {
        for answer in [Answer::Pass, Answer::Cancel, Answer::Wait] {
            assert_eq!(Answer::from_word(&json!(answer.word())), Some(answer));
        }
        assert_eq!(Answer::from_word(&json!("Cancel")), None);
        assert_eq!(Answer::from_word(&json!({"x": 1})), None);
    }

    #[test]
    fn a_line_without_an_id_or_an_op_is_nothing() {
        assert_eq!(FromExtension::decode(b"{\"note\":1}"), None);
        assert_eq!(FromExtension::decode(b"{\"id\":4}"), None);
        assert_eq!(ToExtension::decode(b"{\"id\":4}"), None);
        assert_eq!(FromExtension::decode(b"not json"), None);
    }
}
