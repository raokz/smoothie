use std::sync::mpsc;

use tokio::sync::watch;

pub(crate) struct CancelSwitch {
    asks: Asks,
}

enum Asks {
    Helper(mpsc::Sender<()>),
    Download(watch::Sender<bool>),
}

impl CancelSwitch {
    #[must_use]
    pub(super) fn for_helper(asks: mpsc::Sender<()>) -> CancelSwitch {
        CancelSwitch {
            asks: Asks::Helper(asks),
        }
    }

    #[must_use]
    pub(crate) fn for_download(asks: watch::Sender<bool>) -> CancelSwitch {
        CancelSwitch {
            asks: Asks::Download(asks),
        }
    }

    pub(crate) fn pull_if_running(&self) {
        match &self.asks {
            Asks::Helper(asks) => {
                asks.send(()).ok();
            }
            Asks::Download(asks) => {
                asks.send_replace(true);
            }
        }
    }
}
