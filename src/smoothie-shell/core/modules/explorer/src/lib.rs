use smoothie_core_kit::{args, hub, mailbox, module, options, util};

#[path = "../../../daemon/src/modules"]
pub mod modules {
    use smoothie_core_files::modules::drives;
    use smoothie_core_files::modules::fileops;
    use smoothie_core_files::modules::files;
    use smoothie_core_settings::modules::settings;
    use smoothie_core_theme_settings::modules::theme;

    pub mod explorer;
}

#[cfg(test)]
smoothie_core_testkit::dead_mount_holder_test!();
