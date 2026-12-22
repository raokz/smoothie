mod address;
mod agents;
mod answer;
mod bucket;
mod client;
mod errors;
mod firefox;
mod transfer;

pub(super) use address::{encode, host_of};
pub(super) use client::Api;
pub(super) use errors::{DEAD, Dead, Failed, Unavailable, is_code};
pub(super) use firefox::user_agent;
pub(super) use transfer::fetch_public;

pub(super) const LARGEST_FILE_BYTES: u64 = 1 << 30;
