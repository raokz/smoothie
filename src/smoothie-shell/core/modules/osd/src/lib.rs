use smoothie_core_kit::{args, hub, mailbox, module, util};

#[path = "../../../daemon/src/modules"]
pub mod modules {
    use smoothie_core_display::modules::display;

    pub mod osd;
}
