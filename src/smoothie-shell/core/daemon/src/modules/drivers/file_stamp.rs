use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct FileStamp {
    path: PathBuf,
    modified: Option<SystemTime>,
}

impl FileStamp {
    #[must_use]
    pub(super) fn of(path: PathBuf) -> FileStamp {
        let modified = fs::metadata(&path).and_then(|file| file.modified()).ok();
        FileStamp { path, modified }
    }

    #[must_use]
    pub(super) fn path(&self) -> &Path {
        &self.path
    }
}
