use smoothie_core_kit::{args, mailbox, module, util};

#[path = "../../../daemon/src/modules"]
pub mod modules {
    use smoothie_core_settings::modules::settings;
    use smoothie_core_wallpaper::modules::wallpaper;

    pub mod theme;
}
