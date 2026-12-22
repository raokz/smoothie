use smoothie_core_kit::{hub, mailbox, module, options, util};

#[path = "../../../daemon/src/modules"]
pub mod modules {
    use smoothie_core_theme_settings::modules::theme;

    pub mod portal;
}
