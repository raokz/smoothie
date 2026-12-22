use std::collections::HashMap;

use serde_json::Value;

#[derive(Default)]
pub(super) struct CoreTopics(HashMap<String, Value>);

impl CoreTopics {
    #[must_use]
    pub(super) fn get(&self, topic: &str) -> Option<&Value> {
        self.0.get(topic).filter(|value| !value.is_null())
    }

    pub(super) fn set(&mut self, topic: String, value: Value) {
        self.0.insert(topic, value);
    }
}
