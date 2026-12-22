#[must_use]
pub fn build_id() -> &'static str {
    option_env!("SMOOTHIE_BUILD").unwrap_or(env!("CARGO_PKG_VERSION"))
}
