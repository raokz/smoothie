use std::time::Duration;

use anyhow::{Result, anyhow};
use grammers_client::Client;
use tokio::time::timeout;

use super::sync::{self, peer_ref};
use super::topics::{self, Beside, TopicPage};
use super::{Tg, reach};
use crate::bus::Around;

const WAIT: Duration = Duration::from_secs(10);

pub(super) async fn ids(tg: &Tg, chat: &str, around: Around<'_>) -> Result<Option<Vec<String>>> {
    let message = sync::message_id(around.message)?;
    let topic = tg.topic_in(chat);
    if topic.is_none() && held_whole(tg, chat, message, around)? {
        return Ok(None);
    }
    let asked = async {
        let client = tg.client()?;
        match topic {
            Some(topic) => in_topic(tg, client, chat, topic, around).await,
            None => in_chat(tg, client, chat, around).await,
        }
    };
    let ids = timeout(WAIT, asked)
        .await
        .map_err(|_| anyhow!("Telegram didn't answer in time"))??;
    Ok(Some(ids.iter().map(i32::to_string).collect()))
}

fn held_whole(tg: &Tg, chat: &str, message: i32, around: Around<'_>) -> Result<bool> {
    if reach::whole_from(tg, chat).is_none_or(|whole| message < whole.id) {
        return Ok(false);
    }
    let held = tg
        .store
        .around(chat, around.message, around.before, around.after)?;
    let older = held.iter().position(|id| id == around.message);
    Ok(older.is_some_and(|older| u32::try_from(older).is_ok_and(|older| older >= around.before)))
}

async fn in_chat(tg: &Tg, client: &Client, chat: &str, around: Around<'_>) -> Result<Vec<i32>> {
    let message = sync::message_id(around.message)?;
    let peer = peer_ref(tg, chat).await?;
    let mut ids = Vec::new();
    let mut older = client
        .iter_messages(peer)
        .offset_id(message.saturating_add(1))
        .limit(usize::try_from(around.before)? + 1);
    while let Some(message) = older.next().await? {
        sync::keep(tg, &message, false)?;
        ids.push(message.id());
    }
    ids.reverse();
    if around.after == 0 {
        return Ok(ids);
    }
    let mut newer = client
        .iter_messages(peer)
        .offset_id(message)
        .reverse(true)
        .limit(usize::try_from(around.after)?);
    while let Some(message) = newer.next().await? {
        if still_to_arrive(tg, chat, message.id())? {
            break;
        }
        sync::keep(tg, &message, false)?;
        ids.push(message.id());
    }
    Ok(ids)
}

fn still_to_arrive(tg: &Tg, chat: &str, id: i32) -> Result<bool> {
    let unseen = reach::last_received(tg, chat).is_some_and(|last| id > last);
    Ok(unseen && tg.store.message(chat, &id.to_string())?.is_none())
}

async fn in_topic(
    tg: &Tg,
    client: &Client,
    chat: &str,
    topic: u32,
    around: Around<'_>,
) -> Result<Vec<i32>> {
    let message = sync::message_id(around.message)?;
    let older = TopicPage {
        topic,
        beside: Beside::Before(message.saturating_add(1)),
        limit: i32::try_from(around.before)?.saturating_add(1),
    };
    let mut ids = topics::keep_page(tg, client, chat, older).await?;
    if around.after > 0 {
        let newer = TopicPage {
            topic,
            beside: Beside::After(message),
            limit: i32::try_from(around.after)?,
        };
        ids.extend(topics::keep_page(tg, client, chat, newer).await?);
    }
    Ok(ids)
}
