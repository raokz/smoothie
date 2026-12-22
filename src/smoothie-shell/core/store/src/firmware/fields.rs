use std::collections::HashMap;

use zbus::zvariant::Array;
use zbus::zvariant::OwnedValue;
use zbus::zvariant::Value;

#[derive(Debug, Default)]
pub(super) struct Fields(HashMap<String, OwnedValue>);

impl From<HashMap<String, OwnedValue>> for Fields {
    fn from(fields: HashMap<String, OwnedValue>) -> Fields {
        Fields(fields)
    }
}

impl Fields {
    #[must_use]
    pub(super) fn text(&self, key: &str) -> Option<&str> {
        let value = self.0.get(key)?;
        <&str>::try_from(value).ok()
    }

    #[must_use]
    pub(super) fn owned_text(&self, key: &str) -> String {
        self.text(key).unwrap_or_default().to_string()
    }

    #[must_use]
    pub(super) fn number(&self, key: &str) -> Option<u64> {
        let value = self.0.get(key)?;
        u64::try_from(value)
            .ok()
            .or_else(|| u32::try_from(value).ok().map(u64::from))
    }

    #[must_use]
    pub(super) fn is_true(&self, key: &str) -> bool {
        self.0
            .get(key)
            .is_some_and(|value| matches!(bool::try_from(value), Ok(true)))
    }

    #[must_use]
    pub(super) fn texts(&self, key: &str) -> Vec<String> {
        self.elements(key)
            .iter()
            .filter_map(|element| <&str>::try_from(element).ok())
            .map(String::from)
            .collect()
    }

    fn elements(&self, key: &str) -> &[Value<'_>] {
        self.0
            .get(key)
            .and_then(|value| <&Array<'_>>::try_from(value).ok())
            .map(Array::inner)
            .unwrap_or_default()
    }
}
