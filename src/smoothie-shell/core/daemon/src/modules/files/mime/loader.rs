use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use super::MimeDb;
use crate::util::desktop;

const NO_GLOBS: &str = "__NOGLOBS__";
const FOLDER_NAME: &str = "mime";

struct InstalledRead {
    folders_changed_at: Vec<(PathBuf, Option<SystemTime>)>,
    db: Arc<MimeDb>,
}

static INSTALLED: Mutex<Option<InstalledRead>> = Mutex::new(None);

#[derive(Clone, Copy)]
pub(super) struct Weight {
    weight: u32,
    pattern_length: usize,
}

impl Weight {
    pub(super) fn beats(self, other: Weight) -> bool {
        (self.weight, self.pattern_length) > (other.weight, other.pattern_length)
    }
}

pub(super) struct Match {
    pub(super) mime: String,
    pub(super) weight: Weight,
}

pub(super) struct Pattern {
    pub(super) glob: String,
    pub(super) case_sensitive: bool,
    pub(super) mime: String,
    pub(super) weight: Weight,
}

impl MimeDb {
    #[must_use]
    pub fn load() -> MimeDb {
        let folders: Vec<PathBuf> = desktop::data_dirs()
            .into_iter()
            .map(|dir| dir.join(FOLDER_NAME))
            .filter(|dir| dir.is_dir())
            .collect();
        MimeDb::from_folders(folders)
    }

    #[must_use]
    pub fn installed() -> Arc<MimeDb> {
        let folders_changed_at: Vec<_> = desktop::data_dirs()
            .into_iter()
            .map(|dir| {
                let folder = dir.join(FOLDER_NAME);
                let changed_at = fs::metadata(&folder)
                    .and_then(|metadata| metadata.modified())
                    .ok();
                (folder, changed_at)
            })
            .collect();
        let mut last_read = INSTALLED.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(read) = last_read
            .as_ref()
            .filter(|read| read.folders_changed_at == folders_changed_at)
        {
            return Arc::clone(&read.db);
        }
        let db = Arc::new(MimeDb::load());
        *last_read = Some(InstalledRead {
            folders_changed_at,
            db: Arc::clone(&db),
        });
        db
    }

    #[must_use]
    pub fn from_folders(folders: Vec<PathBuf>) -> MimeDb {
        let mut db = MimeDb::default();
        for folder in &folders {
            if let Ok(text) = fs::read_to_string(folder.join("globs2")) {
                db.add_globs(&text);
            }
            if let Ok(text) = fs::read_to_string(folder.join("aliases")) {
                db.add_aliases(&text);
            }
            if let Ok(text) = fs::read_to_string(folder.join("subclasses")) {
                db.add_parents(&text);
            }
        }
        db.folders = folders;
        db
    }

    fn add_globs(&mut self, text: &str) {
        for line in text.lines().filter(|line| !line.starts_with('#')) {
            let mut fields = line.split(':');
            let (Some(weight), Some(mime), Some(glob)) =
                (fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            if glob == NO_GLOBS {
                continue;
            }
            let case_sensitive = fields.next().is_some_and(|flags| flags.contains("cs"));
            let weight = Weight {
                weight: weight.parse().unwrap_or_default(),
                pattern_length: glob.len(),
            };
            self.add_glob(glob, case_sensitive, mime, weight);
        }
    }

    fn add_glob(&mut self, glob: &str, case_sensitive: bool, mime: &str, weight: Weight) {
        let has_wildcard = |text: &str| text.contains(['*', '?', '[']);
        let suffix = glob.strip_prefix("*.").filter(|rest| !has_wildcard(rest));
        let (table, key) = match suffix {
            Some(suffix) if case_sensitive => {
                (&mut self.case_sensitive_suffixes, suffix.to_string())
            }
            Some(suffix) => (&mut self.suffixes, suffix.to_lowercase()),
            None if !has_wildcard(glob) && !case_sensitive => {
                (&mut self.literals, glob.to_lowercase())
            }
            None => {
                self.patterns.push(Pattern {
                    glob: if case_sensitive {
                        glob.to_string()
                    } else {
                        glob.to_lowercase()
                    },
                    case_sensitive,
                    mime: mime.to_string(),
                    weight,
                });
                return;
            }
        };
        let earlier_wins = table
            .get(&key)
            .is_some_and(|known| !weight.beats(known.weight));
        if !earlier_wins {
            table.insert(
                key,
                Match {
                    mime: mime.to_string(),
                    weight,
                },
            );
        }
    }

    fn add_aliases(&mut self, text: &str) {
        for (alias, mime) in text.lines().filter_map(|line| line.split_once(' ')) {
            self.aliases
                .entry(alias.to_string())
                .or_insert_with(|| mime.to_string());
        }
    }

    fn add_parents(&mut self, text: &str) {
        for (mime, parent) in text.lines().filter_map(|line| line.split_once(' ')) {
            self.parents
                .entry(mime.to_string())
                .or_default()
                .push(parent.to_string());
        }
    }
}
