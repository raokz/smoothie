use smoothie_core_kit::{mailbox, module, util};

#[path = "../../../daemon/src/modules"]
pub mod modules {
    use smoothie_core_activity::modules::activity;
    use smoothie_core_hypr_socket::modules::hypr;

    pub mod about;
}
