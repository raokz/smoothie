pub mod age;
pub mod inotify;
pub mod lines;
pub mod py;
pub mod sysfs;

mod clock;
mod detached;
mod extension_package;
mod fd;
mod remove_if_present;
mod send_if_listening;

pub use clock::{mono, ms_since_epoch, now_ms, now_s, now_whole_s, sleep_until, time_asleep};
pub use detached::{reaped_when_done, spawn_detached, spawn_in_own_session};
pub use extension_package::{is_extension_package, package_of};
pub use fd::{process_exit, readable_fd};
pub use remove_if_present::remove_if_present;
pub use send_if_listening::send_if_listening;
