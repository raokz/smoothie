use smoothie_core_kit::{args, hub, mailbox, module, options, util};

#[path = "../../../daemon/src/modules"]
pub mod modules {
    #[cfg(test)]
    use smoothie_core_bluetooth::modules::bluetooth;
    use smoothie_core_display::modules::display;
    use smoothie_core_hypr::modules::hypr;
    use smoothie_core_settings::modules::settings;
    use smoothie_core_welcome::modules::welcome;
    #[cfg(test)]
    use smoothie_core_wifi::modules::wifi;

    pub mod launcher;
}
