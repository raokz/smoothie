use serde_json::Value;

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct ServiceOutcome {
    pub(super) started: Vec<String>,
    pub(super) not_started: Vec<String>,
    pub(super) joined: Vec<String>,
}

impl ServiceOutcome {
    #[must_use]
    pub(super) fn told_by_helper(done: &Value) -> ServiceOutcome {
        ServiceOutcome {
            started: names(done, "started"),
            not_started: names(done, "not_started"),
            joined: names(done, "joined"),
        }
    }
}

fn names(done: &Value, field: &str) -> Vec<String> {
    done.get(field)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(String::from)
        .collect()
}
