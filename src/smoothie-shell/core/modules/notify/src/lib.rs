use smoothie_core_kit::{args, hooks, mailbox, module, options, util};

#[path = "../../../daemon/src/modules"]
pub mod modules {
    use smoothie_core_sounds::modules::sounds;

    pub mod notify;
}
