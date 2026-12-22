use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use super::entry::Entry;
use super::entry_file::entry;

#[must_use]
pub fn all(dirs: &[PathBuf], langs: &[String], path: &[PathBuf]) -> Vec<Entry> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for dir in dirs {
        let apps = dir.join("applications");
        let mut files = Vec::new();
        walk(&apps, &apps, &mut files);
        files.sort();
        for (id, file) in files {
            if !seen.insert(id.clone()) {
                continue;
            }
            if let Some(found) = fs::read_to_string(&file)
                .ok()
                .and_then(|text| entry(&id, &text, langs, path))
            {
                out.push(Entry {
                    data_dir: dir.clone(),
                    file,
                    ..found
                });
            }
        }
    }
    out
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(listing) = fs::read_dir(dir) else {
        return;
    };
    for dir_entry in listing.flatten() {
        let path = dir_entry.path();
        if dir_entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            walk(root, &path, out);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "desktop")
            && let Ok(relative) = path.strip_prefix(root)
        {
            out.push((relative.to_string_lossy().replace('/', "-"), path));
        }
    }
}
