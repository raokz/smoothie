use smoothie_core_kit::{mailbox, module};

#[path = "../../../daemon/src/modules"]
pub mod modules {
    use smoothie_core_files::modules::drives;
    use smoothie_core_settings::modules::settings;

    pub mod viewer;
}
