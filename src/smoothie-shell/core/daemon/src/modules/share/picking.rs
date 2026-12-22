use tokio::time::Instant;

use super::offer::Offer;
use super::screens::Screens;
use super::workspaces::Shown;
use crate::mailbox::Reply;

pub(super) struct Picking {
    pub serial: u64,
    pub row: String,
    pub reply: Reply,
    pub offer: Offer,
    pub screens: Screens,
    pub before: Option<Shown>,
    pub began: Instant,
    pub named: bool,
}
