use smoothie_core_kit::{hooks, hub, mailbox, module, util};

#[path = "../../../daemon/src/modules"]
pub mod modules {
    use smoothie_core_bar::modules::bar;
    use smoothie_core_theme_settings::modules::theme;

    pub mod ext;
}
