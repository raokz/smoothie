use smoothie_core_kit::{mailbox, module, util};

#[path = "../../../daemon/src/modules"]
pub mod modules {
    use smoothie_core_clicks::modules::clicks;
    use smoothie_core_theme_settings::modules::theme;

    pub mod sounds;
}
