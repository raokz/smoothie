#[cfg(test)]
use smoothie_core_kit::options;
use smoothie_core_kit::{args, hub, mailbox, module, util};

#[path = "../../../daemon/src/modules"]
pub mod modules {
    use smoothie_core_about::modules::about;
    use smoothie_core_activity::modules::activity;

    pub mod drivers;
}
