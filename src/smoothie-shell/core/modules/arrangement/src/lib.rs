use smoothie_core_kit::{args, hub, mailbox, module, util};

#[path = "../../../daemon/src/modules"]
pub mod modules {
    use smoothie_core_handlers::modules::spawn;
    use smoothie_core_hypr_socket::modules::hypr;
    use smoothie_core_idle::modules::idle;
    use smoothie_core_settings::modules::settings;
    use smoothie_core_theme_settings::modules::theme;

    pub mod arrangement;
    pub mod link;
}
