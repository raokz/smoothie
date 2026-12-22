use crate::lock::lock;
use anyhow::Result;
use rusqlite::{OptionalExtension, params};

use super::names::{Names, title};
use super::types::Oldest;
use super::{Shown, Store};

impl Store {
    fn sender_name(row: &rusqlite::Row) -> rusqlite::Result<String> {
        let (sender, pushed): (String, String) = (row.get(1)?, row.get(2)?);
        let mut names = Names {
            saved: row.get(12)?,
            own: row.get(13)?,
            number: row.get(14)?,
        };
        if names.own.is_empty() {
            names.own = pushed;
        }
        if sender.is_empty() {
            return Ok(String::new());
        }
        Ok(title(&names, &sender, true, false))
    }

    fn shown(row: &rusqlite::Row) -> rusqlite::Result<Shown> {
        Ok(Shown {
            id: row.get(0)?,
            sender: row.get(1)?,
            name: Self::sender_name(row)?,
            me: row.get(3)?,
            ts: row.get(4)?,
            kind: row.get(5)?,
            text: row.get(6)?,
            quoted: row.get(7)?,
            status: row.get(8)?,
            media: row.get(9)?,
            reactions: row.get(10)?,
            edited: row.get(11)?,
            starred: row.get(15)?,
            reacted: row.get(16)?,
            parent: row.get(17)?,
            in_chat: row.get(18)?,
            replies: row.get(19)?,
            last_reply: row.get(20)?,
            repliers: row
                .get::<_, String>(21)?
                .lines()
                .map(|id| (id.to_string(), String::new()))
                .collect(),
            following: row.get(22)?,
            unread_replies: row.get(23)?,
            quoted_id: row.get(24)?,
            ..Shown::default()
        })
    }

    const SHOWN: &str = concat!(
        "SELECT m.id, m.sender, m.sender_name,
            m.from_me, m.ts, m.kind, m.text, m.quoted, m.status, m.media,
            COALESCE((SELECT group_concat(emoji || CASE WHEN n > 1 THEN ' ' || n ELSE '' END, ' ') FROM
                (SELECT emoji, COUNT(*) n FROM reactions r WHERE r.chat = m.chat AND r.message = m.id
                 GROUP BY emoji ORDER BY n DESC, emoji)), ''),
            m.edited, ",
        known!("m.sender"),
        ", m.starred,
            COALESCE((SELECT emoji FROM reactions r WHERE r.chat = m.chat AND r.message = m.id AND r.sender = ''), ''),
            m.parent, m.in_chat, COALESCE(rp.count, 0), COALESCE(rp.last_ts, 0), COALESCE(rp.repliers, ''),
            COALESCE(rp.following, 0), COALESCE(rp.unread, 0), m.quoted_id
            FROM messages m LEFT JOIN replies rp ON rp.chat = m.chat AND rp.parent = m.id"
    );

    pub(crate) fn messages(&self, chat: &str, before: i64, limit: u32) -> Result<Vec<Shown>> {
        let from = self.whole(chat).map_or(i64::MIN, |(_, ts)| ts);
        self.messages_from(chat, from, before, limit)
    }

    pub(crate) fn messages_anywhere(
        &self,
        chat: &str,
        before: i64,
        limit: u32,
    ) -> Result<Vec<Shown>> {
        self.messages_from(chat, i64::MIN, before, limit)
    }

    pub(crate) fn whole(&self, chat: &str) -> Option<(String, i64)> {
        lock(&self.db)
            .query_row(
                "SELECT whole_id, whole_ts FROM chats WHERE id = ?1 AND whole_id != ''",
                params![chat],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .ok()
            .flatten()
    }

    pub(crate) fn set_whole(&self, chat: &str, id: &str, ts: i64) -> Result<()> {
        lock(&self.db).execute(
            "UPDATE chats SET whole_id = ?2, whole_ts = ?3 WHERE id = ?1",
            params![chat, id, ts],
        )?;
        Ok(())
    }

    fn messages_from(&self, chat: &str, from: i64, before: i64, limit: u32) -> Result<Vec<Shown>> {
        let db = lock(&self.db);
        let me = Self::me(&db);
        let before = if before <= 0 { i64::MAX } else { before };
        let sql = format!(
            "{} WHERE m.chat = ?1 AND m.ts <= ?2 AND m.ts >= ?4 AND (m.parent = '' OR m.in_chat = 1) ORDER BY m.ts DESC, m.id DESC LIMIT ?3",
            Self::SHOWN
        );
        let mut query = db.prepare_cached(&sql)?;
        let rows = query.query_map(params![chat, before, limit, from], Self::shown)?;
        let mut rows: Vec<Shown> = rows.collect::<rusqlite::Result<_>>()?;
        rows.reverse();
        for row in &mut rows {
            Self::name_mentions(&db, row, &me, chat.ends_with("@g.us"));
            Self::name_repliers(&db, row);
        }
        Ok(rows)
    }

    pub(crate) fn around(
        &self,
        chat: &str,
        message: &str,
        before: u32,
        after: u32,
    ) -> Result<Vec<String>> {
        let from = self.whole(chat).map_or(i64::MIN, |(_, ts)| ts);
        let db = lock(&self.db);
        let side = |newer: bool, limit: u32| -> Result<Vec<String>> {
            let (beyond, order) = if newer { (">", "ASC") } else { ("<", "DESC") };
            let mut query = db.prepare_cached(&format!(
                "SELECT m.id FROM messages m JOIN messages here ON here.chat = m.chat AND here.id = ?2
                 WHERE m.chat = ?1 AND m.ts >= ?3 AND here.ts >= ?3 AND (m.parent = '' OR m.in_chat = 1)
                 AND (m.ts, m.id) {beyond} (here.ts, here.id) ORDER BY m.ts {order}, m.id {order} LIMIT ?4"
            ))?;
            let rows = query.query_map(params![chat, message, from, limit], |row| row.get(0))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        };
        let here: Option<String> = db
            .query_row(
                "SELECT id FROM messages WHERE chat = ?1 AND id = ?2 AND ts >= ?3 AND (parent = '' OR in_chat = 1)",
                params![chat, message, from],
                |row| row.get(0),
            )
            .optional()?;
        let mut ids = side(false, before)?;
        ids.reverse();
        ids.extend(here);
        ids.extend(side(true, after)?);
        Ok(ids)
    }

    pub(crate) fn replies(
        &self,
        chat: &str,
        parent: &str,
        before: i64,
        limit: u32,
    ) -> Result<Vec<Shown>> {
        let db = lock(&self.db);
        let me = Self::me(&db);
        let before = if before <= 0 { i64::MAX } else { before };
        let sql = format!(
            "{} WHERE m.chat = ?1 AND m.parent = ?2 AND m.ts <= ?3 ORDER BY m.ts DESC, m.id DESC LIMIT ?4",
            Self::SHOWN
        );
        let mut query = db.prepare_cached(&sql)?;
        let rows = query.query_map(params![chat, parent, before, limit], Self::shown)?;
        let mut rows: Vec<Shown> = rows.collect::<rusqlite::Result<_>>()?;
        rows.reverse();
        for row in &mut rows {
            Self::name_mentions(&db, row, &me, chat.ends_with("@g.us"));
        }
        Ok(rows)
    }

    pub(crate) fn message(&self, chat: &str, id: &str) -> Result<Option<Shown>> {
        let db = lock(&self.db);
        let sql = format!("{} WHERE m.chat = ?1 AND m.id = ?2", Self::SHOWN);
        let mut shown = db
            .query_row(&sql, params![chat, id], Self::shown)
            .optional()?;
        if let Some(shown) = shown.as_mut() {
            Self::name_mentions(&db, shown, &Self::me(&db), chat.ends_with("@g.us"));
            Self::name_repliers(&db, shown);
        }
        Ok(shown)
    }

    pub(crate) fn search(
        &self,
        chat: &str,
        query: &str,
        limit: u32,
    ) -> Result<Vec<(String, String)>> {
        let query = query.trim();
        if query.is_empty() {
            return Ok(Vec::new());
        }
        let db = lock(&self.db);
        let pattern = format!(
            "%{}%",
            query
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_")
        );
        let mut q = db.prepare_cached(
            "SELECT chat, id FROM messages WHERE (?1 = '' OR chat = ?1) AND kind NOT IN ('notice', 'deleted')
             AND text LIKE ?2 ESCAPE '\\' ORDER BY ts DESC LIMIT ?3",
        )?;
        let rows = q.query_map(params![chat, pattern, limit], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn chats_with(&self, message: &str, except: &str) -> Result<Vec<String>> {
        let db = lock(&self.db);
        let mut query =
            db.prepare_cached("SELECT chat FROM messages WHERE id = ?1 AND (?2 = '' OR substr(chat, 1, length(?2)) != ?2)")?;
        let rows = query.query_map(params![message, except], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn newest(&self, chat: &str) -> Option<(String, i64)> {
        let db = lock(&self.db);
        db.query_row(
            "SELECT id, ts FROM messages WHERE chat = ?1 AND (parent = '' OR in_chat = 1) ORDER BY ts DESC, id DESC LIMIT 1",
            params![chat],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .ok()
        .flatten()
    }

    pub(crate) fn newest_ids(&self, chat: &str, limit: u32) -> Result<Vec<String>> {
        let db = lock(&self.db);
        let mut query = db.prepare_cached(
            "SELECT id FROM messages WHERE chat = ?1 ORDER BY ts DESC, id DESC LIMIT ?2",
        )?;
        let rows = query.query_map(params![chat, limit], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn unread_messages(&self, chat: &str) -> Result<Vec<(String, String)>> {
        let db = lock(&self.db);
        let mut query = db.prepare_cached(
            "SELECT id, sender FROM messages WHERE chat = ?1 AND from_me = 0
             ORDER BY ts DESC LIMIT (SELECT MAX(unread, 1) FROM chats WHERE id = ?1)",
        )?;
        let rows = query.query_map(params![chat], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn oldest(&self, chat: &str) -> Result<(u32, Option<Oldest>)> {
        let db = lock(&self.db);
        let count = db.query_row(
            "SELECT COUNT(*) FROM messages WHERE chat = ?1",
            params![chat],
            |row| row.get(0),
        )?;
        let oldest = db
            .query_row(
                "SELECT id, from_me, ts FROM messages WHERE chat = ?1 ORDER BY ts ASC, id ASC LIMIT 1",
                params![chat],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        Ok((count, oldest))
    }

    pub(crate) fn oldest_in_chat(&self, chat: &str) -> Option<(String, i64)> {
        let db = lock(&self.db);
        db.query_row(
            "SELECT id, ts FROM messages WHERE chat = ?1 AND (parent = '' OR in_chat = 1) ORDER BY ts ASC, id ASC LIMIT 1",
            params![chat],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .ok()
        .flatten()
    }
}
