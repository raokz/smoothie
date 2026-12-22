use smoothie_core_kit::{hub, mailbox, module, util};

#[path = "../../../daemon/src/modules"]
pub mod modules {
    use smoothie_core_bar::modules::bar;
    use smoothie_core_input::modules::input;
    use smoothie_core_launch::modules::launch;
    use smoothie_core_theme_settings::modules::theme;
    use smoothie_core_windows::modules::windows;

    pub mod hypr;
}
