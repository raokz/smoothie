use crate::lock::lock;
use anyhow::Result;

use super::{Tg, topics};
use crate::bus::Backend;
use crate::store::Shown;

const WIDER: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Mark {
    pub(super) id: i32,
    pub(super) ts: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Stretch {
    from: Mark,
    to: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Reach {
    whole: Option<Mark>,
    earlier: Option<Stretch>,
}

impl Reach {
    fn newest_is(self, last: Mark, held: Option<i32>) -> Self {
        match (self.whole, held) {
            (Some(whole), Some(to)) if skips(to, last.id) && last.id > whole.id => Self {
                whole: Some(last),
                earlier: self
                    .earlier
                    .filter(|earlier| to <= earlier.to)
                    .or(Some(Stretch { from: whole, to })),
            },
            (Some(_), Some(_)) => self,
            _ => Self {
                whole: Some(last),
                earlier: None,
            },
        }
    }

    fn newest_page_to(self, oldest: Mark, held: Option<i32>) -> Self {
        self.newest_is(oldest, held).page_to(oldest)
    }

    fn page_to(self, oldest: Mark) -> Self {
        let lower = |mark: Mark| {
            if mark.id < oldest.id { mark } else { oldest }
        };
        let whole = self.whole.map_or(oldest, lower);
        match self.earlier {
            Some(earlier) if !skips(earlier.to, whole.id) => Self {
                whole: Some(if earlier.from.id < whole.id {
                    earlier.from
                } else {
                    whole
                }),
                earlier: None,
            },
            earlier => Self {
                whole: Some(whole),
                earlier,
            },
        }
    }
}

pub(super) fn whole_from(tg: &Tg, chat: &str) -> Option<Mark> {
    let (id, ts) = tg.store.whole(chat)?;
    Some(Mark {
        id: id.parse().ok()?,
        ts,
    })
}

fn change(tg: &Tg, chat: &str, to: impl FnOnce(Reach) -> Reach) -> Result<()> {
    let mut earlier = lock(&tg.earlier);
    let was = Reach {
        whole: whole_from(tg, chat),
        earlier: earlier.get(chat).copied(),
    };
    let now = to(was);
    if now.whole != was.whole
        && let Some(mark) = now.whole
    {
        tg.store.set_whole(chat, &mark.id.to_string(), mark.ts)?;
    }
    match now.earlier {
        Some(stretch) => earlier.insert(chat.to_string(), stretch),
        None => earlier.remove(chat),
    };
    Ok(())
}

pub(super) fn newest_is(tg: &Tg, chat: &str, last: Mark, held: Option<i32>) -> Result<()> {
    change(tg, chat, |reach| reach.newest_is(last, held))
}

pub(super) fn newest_page_to(tg: &Tg, chat: &str, oldest: Mark, held: Option<i32>) -> Result<()> {
    change(tg, chat, |reach| reach.newest_page_to(oldest, held))
}

pub(super) fn last_received(tg: &Tg, chat: &str) -> Option<i32> {
    lock(&tg.last_received).get(chat).copied()
}

pub(super) fn receive(tg: &Tg, chat: &str, id: i32) {
    lock(&tg.last_received)
        .entry(chat.to_string())
        .and_modify(|last| *last = (*last).max(id))
        .or_insert(id);
}

pub(super) fn skips(before: i32, id: i32) -> bool {
    id > before.saturating_add(1)
}

pub(super) fn page_to(tg: &Tg, chat: &str, oldest: Mark) -> Result<()> {
    change(tg, chat, |reach| reach.page_to(oldest))
}

pub(super) fn topic_from(tg: &Tg, chat: &str, topic: u32) -> Option<i32> {
    lock(&tg.topic_from)
        .get(&(chat.to_string(), topic))
        .copied()
}

pub(super) fn topic_page_to(tg: &Tg, chat: &str, topic: u32, oldest: i32) {
    lock(&tg.topic_from)
        .entry((chat.to_string(), topic))
        .and_modify(|from| *from = (*from).min(oldest))
        .or_insert(oldest);
}

fn in_reach(message: &Shown, whole: Option<Mark>, topic: u32, topic_from: Option<i32>) -> bool {
    whole.is_none_or(|mark| message.ts >= mark.ts)
        || (message.topic == topic
            && topic_from
                .zip(message.id.parse().ok())
                .is_some_and(|(from, id): (i32, i32)| id >= from))
}

pub(super) fn topic_messages(
    tg: &Tg,
    chat: &str,
    topic: u32,
    before: i64,
    limit: u32,
) -> Result<Vec<Shown>> {
    let whole = whole_from(tg, chat);
    let from = topic_from(tg, chat, topic);
    let wanted = usize::try_from(limit)?;
    let mut asked = limit;
    loop {
        let mut rows = tg.store.messages_anywhere(chat, before, asked)?;
        let all = rows.len() < usize::try_from(asked)?;
        for row in &mut rows {
            topics::dress(tg, chat, row);
        }
        rows.retain(|row| in_reach(row, whole, topic, from));
        if all || rows.len() >= wanted {
            let mut page = rows.split_off(rows.len().saturating_sub(wanted));
            for row in &mut page {
                tg.dress(chat, row);
            }
            return Ok(page);
        }
        asked = asked.saturating_mul(WIDER);
    }
}

#[cfg(test)]
mod tests;
