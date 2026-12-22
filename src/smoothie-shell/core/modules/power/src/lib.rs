use smoothie_core_kit::{hub, mailbox, module, util};

#[path = "../../../daemon/src/modules"]
pub mod modules {
    use smoothie_core_display::modules::display;
    use smoothie_core_idle::modules::idle;

    pub mod power;
}
