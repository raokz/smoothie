use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Mutex;

use smoothie_link_core::lock;
use tokio::sync::oneshot;
use zbus::fdo;
use zbus::interface;
use zbus::zvariant::OwnedValue;

use super::Event;
use super::Events;
use super::Wish;
use super::held::View;
use super::words;

pub(super) const BUS_NAME: &str = "org.smoothie.Inbox.Phone";
pub(super) const OBJECT_PATH: &str = "/org/smoothie/Inbox";
const CONNECTED: &str = "connected";
const BUSY: &str = "Calls have stopped";
const ONLY_ON_PHONE: &str = "Answer on your phone";
const NOT_HERE: &str = "This call is not on this laptop";

pub(super) struct Phone {
    view: Arc<Mutex<View>>,
    wishes: Events,
}

impl Phone {
    pub(super) fn new(view: Arc<Mutex<View>>, wishes: Events) -> Self {
        Self { view, wishes }
    }
}

impl Phone {
    fn queue(&self, wish: Wish) -> fdo::Result<()> {
        self.wishes
            .send(Event::Wish(wish))
            .map_err(|_| fdo::Error::Failed(BUSY.to_owned()))
    }
}

#[interface(name = "org.smoothie.Inbox1")]
impl Phone {
    async fn answer(&self) -> fdo::Result<()> {
        let own = lock(&self.view).own;
        if own.answering() {
            return Err(fdo::Error::Failed(words::TAKING.to_owned()));
        }
        if !own.answer {
            return Err(fdo::Error::Failed(ONLY_ON_PHONE.to_owned()));
        }
        let (reply, answered) = oneshot::channel();
        self.queue(Wish::Answer(reply))?;
        answered
            .await
            .map_err(|_| fdo::Error::Failed(words::NO_LINK_NOTE.to_owned()))?
            .map_err(fdo::Error::Failed)
    }

    fn hang_up(&self) -> fdo::Result<()> {
        if lock(&self.view).own.answering() {
            return Err(fdo::Error::Failed(words::TAKING.to_owned()));
        }
        self.queue(Wish::HangUp)
    }

    fn mute(&self, on: bool) -> fdo::Result<()> {
        if lock(&self.view).own.here.is_none() {
            return Err(fdo::Error::Failed(NOT_HERE.to_owned()));
        }
        self.queue(Wish::Mute(on))
    }

    #[zbus(property)]
    #[expect(
        clippy::unused_self,
        reason = "a D-Bus property is read through the object"
    )]
    fn state(&self) -> String {
        CONNECTED.to_owned()
    }

    #[zbus(property)]
    #[expect(
        clippy::unused_self,
        reason = "a D-Bus property is read through the object"
    )]
    fn unread(&self) -> u32 {
        0
    }

    #[zbus(property)]
    #[expect(
        clippy::unused_self,
        reason = "a D-Bus property is read through the object"
    )]
    fn chats(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn account(&self) -> String {
        lock(&self.view).account.clone()
    }

    #[zbus(property)]
    fn call(&self) -> HashMap<String, OwnedValue> {
        lock(&self.view).dict()
    }
}
