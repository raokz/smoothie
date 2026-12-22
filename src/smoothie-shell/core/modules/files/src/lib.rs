use smoothie_core_kit::{args, hub, mailbox, module, options, util};

pub mod modules;

#[cfg(test)]
smoothie_core_kit::helper_child_test!(modules::helper_ops::run);

#[cfg(test)]
smoothie_core_testkit::dead_mount_holder_test!();
