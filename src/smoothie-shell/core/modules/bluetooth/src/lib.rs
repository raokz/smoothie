use smoothie_core_kit::{mailbox, module, util};

#[path = "../../../daemon/src/modules"]
pub mod modules {
    use smoothie_core_idle::modules::idle;
    use smoothie_core_media::modules::media;

    pub mod bluetooth;
}
