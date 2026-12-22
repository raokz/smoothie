use anyhow::Result;

use super::imap::Row;
use super::mail::{self, Mail, SHAPE};
use crate::store::Store;

const TRIES: u32 = 2;

fn unfinished_key(gmail_id: u64) -> String {
    format!("reading:{SHAPE}:{gmail_id}")
}

pub(super) fn read(store: &Store, row: &Row, arrived: i64) -> Result<Option<Mail>> {
    let key = unfinished_key(row.gmail_id);
    let unfinished: u32 = store
        .meta(&key)
        .and_then(|tries| tries.parse().ok())
        .unwrap_or(0);
    if unfinished >= TRIES {
        return Ok(mail::read_headers(&row.data, row.gmail_id, arrived));
    }
    store.set_meta(&key, &(unfinished + 1).to_string())?;
    let read = mail::read(&row.data, row.gmail_id, arrived);
    store.forget_meta(&key)?;
    Ok(read)
}

#[cfg(test)]
mod tests {
    use super::{TRIES, read, unfinished_key};
    use crate::gmail::imap::Row;
    use crate::gmail::mail::UNREADABLE;
    use crate::store::Store;

    fn row() -> Row {
        Row {
            gmail_id: 7,
            data: b"Message-ID: <a@b>\r\nSubject: Lunch\r\nFrom: alice@example.com\r\n\r\nFriday?"
                .to_vec(),
            ..Row::default()
        }
    }

    #[test]
    fn a_mail_read_to_the_end_leaves_no_mark() {
        let store = Store::in_memory().unwrap();
        let mail = read(&store, &row(), 0).unwrap().unwrap();
        assert_eq!(mail.text, "Friday?");
        assert_eq!(store.meta(&unfinished_key(7)), None);
    }

    #[test]
    fn a_mail_that_ended_the_daemon_each_time_is_kept_by_its_headers() {
        let store = Store::in_memory().unwrap();
        store
            .set_meta(&unfinished_key(7), &(TRIES - 1).to_string())
            .unwrap();
        assert_eq!(read(&store, &row(), 0).unwrap().unwrap().text, "Friday?");
        store
            .set_meta(&unfinished_key(7), &TRIES.to_string())
            .unwrap();
        for _ in 0..2 {
            let mail = read(&store, &row(), 0).unwrap().unwrap();
            assert_eq!((mail.id.as_str(), mail.subject.as_str()), ("a@b", "Lunch"));
            assert_eq!(mail.from.address, "alice@example.com");
            assert_eq!(mail.text, UNREADABLE);
            assert!(!mail.stale());
        }
    }
}
