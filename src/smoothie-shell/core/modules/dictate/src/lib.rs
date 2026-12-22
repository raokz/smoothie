use smoothie_core_kit::{args, mailbox, module, util};

#[path = "../../../daemon/src/modules"]
pub mod modules {
    use smoothie_core_activity::modules::activity;

    pub mod dictate;
}
