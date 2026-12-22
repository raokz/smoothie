use smoothie_core_kit::{args, hub, mailbox, module, util};

#[path = "../../../daemon/src/modules"]
pub mod modules {
    use smoothie_core_handlers::modules::spawn;
    use smoothie_core_launcher::modules::launcher;

    pub mod calendar;
}
