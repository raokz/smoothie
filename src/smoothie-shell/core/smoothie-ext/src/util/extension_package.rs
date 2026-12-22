const EXTENSION_PACKAGE_PREFIX: &str = "smoothie-ext-";

#[must_use]
pub fn package_of(id: &str) -> String {
    format!("{EXTENSION_PACKAGE_PREFIX}{id}")
}

#[must_use]
pub fn is_extension_package(name: &str) -> bool {
    name.strip_prefix(EXTENSION_PACKAGE_PREFIX)
        .is_some_and(|id| !id.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_extension_package_is_smoothie_ext_and_its_id() {
        assert_eq!(package_of("claude"), "smoothie-ext-claude");
        assert!(is_extension_package(&package_of("claude")));
        assert!(!is_extension_package("smoothie-ext-"));
        assert!(!is_extension_package("smoothie-extras"));
        assert!(!is_extension_package("smoothie-shell"));
        assert!(!is_extension_package("python-smoothie-ext-claude"));
    }
}
