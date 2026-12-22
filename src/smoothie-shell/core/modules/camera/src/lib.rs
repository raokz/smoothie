use smoothie_core_kit::{args, mailbox, module, util};

#[path = "../../../daemon/src/modules"]
pub mod modules {
    use smoothie_core_settings::modules::settings;
    use smoothie_core_theme_settings::modules::theme;

    pub mod camera;
}
