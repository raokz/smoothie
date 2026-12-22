use smoothie_core_kit::{hub, mailbox, module, util};

#[path = "../../../daemon/src/modules"]
pub mod modules {
    use smoothie_core_handlers::modules::spawn;
    use smoothie_core_hypr_socket::modules::hypr;
    use smoothie_core_theme_settings::modules::theme;
    use smoothie_core_windows::modules::windows;

    pub mod dock;
}
