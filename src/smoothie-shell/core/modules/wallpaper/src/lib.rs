use smoothie_core_kit::{hub, mailbox, module, util};

#[path = "../../../daemon/src/modules"]
pub mod modules {
    use smoothie_core_depth::modules::depth;
    use smoothie_core_theme_settings::modules::theme;

    pub mod wallpaper;
}
