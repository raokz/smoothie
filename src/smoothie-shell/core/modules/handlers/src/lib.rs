use smoothie_core_kit::{args, hub, mailbox, module, util};

#[path = "../../../daemon/src/modules"]
pub mod modules {
    use smoothie_core_files::modules::files;
    use smoothie_core_launch::modules::launch;
    use smoothie_core_viewer::modules::viewer;

    pub mod handlers;
    pub mod spawn;
}
