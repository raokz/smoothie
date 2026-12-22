use std::ffi::{OsStr, OsString};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use rustix::fs::{CWD, RenameFlags};
use rustix::io::Errno;
use serde_json::{Value, json};

use super::download;
use super::kept_favourites;
use super::setting::{picture_extension, removed};
use super::state::wallpaper_dir;
use crate::mailbox::{Cmd, CmdError};
use crate::util::free_name::{LONGEST_NAME_BYTES, cut_to_fit, numbered};
use crate::util::{file_uri, now_ms, xdg};

const DOWNLOAD_DIR: &str = "DOWNLOAD";
const DOWNLOADS_UNDER_HOME: &str = "Downloads";
const SAVED_FOLDER: &str = "wallpapers";
const UNNAMED_STEM: &str = "wallpaper";
const PART_PREFIX: &str = ".smoothie-save-";
const PART_SUFFIX: &str = ".part";

const DOWNLOAD_WITHIN: Duration = Duration::from_mins(2);
pub(super) const SAVE_TIMEOUT: Duration = DOWNLOAD_WITHIN.saturating_add(Duration::from_mins(1));

static PARTS_STARTED: AtomicU64 = AtomicU64::new(0);

pub(super) async fn answer(cmd: Cmd) {
    let saved = match url_of(&cmd.args) {
        Ok(url) => saved(&url).await,
        Err(error) => Err(error),
    };
    cmd.reply
        .send(saved.map(|path| json!({"path": path.display().to_string()})));
}

fn url_of(args: &Value) -> Result<String, CmdError> {
    args.get("url")
        .and_then(Value::as_str)
        .filter(|url| url.starts_with("https://"))
        .map(str::to_string)
        .ok_or_else(|| CmdError::bad_request("url: an https address".into()))
}

fn saved_folder() -> PathBuf {
    xdg::user_dir_named(DOWNLOAD_DIR)
        .unwrap_or_else(|| xdg::home().join(DOWNLOADS_UNDER_HOME))
        .join(SAVED_FOLDER)
}

async fn saved(url: &str) -> Result<PathBuf, CmdError> {
    let folder = saved_folder();
    tokio::fs::create_dir_all(&folder)
        .await
        .map_err(|error| failed(&folder, &error))?;
    stale_parts_removed(&folder).await;
    let part = folder.join(format!(
        "{PART_PREFIX}{}-{}{PART_SUFFIX}",
        now_ms(),
        PARTS_STARTED.fetch_add(1, Ordering::Relaxed)
    ));
    let landed = match fetched_into(url, &part).await {
        Ok(extension) => landed(&part, &folder, &stem_of_url(url), extension).await,
        Err(error) => Err(error),
    };
    if landed.is_err() {
        removed(&part).await;
    }
    landed
}

async fn fetched_into(url: &str, part: &Path) -> Result<&'static str, CmdError> {
    let copied = match kept_original(url).await {
        Some(kept) => match tokio::fs::copy(&kept, part).await {
            Ok(_) => true,
            Err(error) => {
                log::debug!("{}: {error}, downloading instead", kept.display());
                false
            }
        },
        None => false,
    };
    if !copied {
        download::downloaded_within(url, part, DOWNLOAD_WITHIN).await?;
    }
    picture_extension(part).await
}

async fn landed(
    part: &Path,
    folder: &Path,
    stem: &str,
    extension: &'static str,
) -> Result<PathBuf, CmdError> {
    let (part, folder_owned, stem) = (part.to_path_buf(), folder.to_path_buf(), stem.to_string());
    tokio::task::spawn_blocking(move || {
        landed_under_free_name(&part, &folder_owned, &stem, extension)
    })
    .await
    .map_err(|error| CmdError::new("failed", error.to_string()))?
    .map_err(|error| failed(folder, &error))
}

enum Landing {
    Landed,
    Taken,
    Unsupported,
}

fn landed_under_free_name(
    part: &Path,
    folder: &Path,
    stem: &str,
    extension: &str,
) -> io::Result<PathBuf> {
    let suffix = format!(".{extension}");
    let mut wanted = OsString::from(OsStr::from_bytes(cut_to_fit(
        stem.as_bytes(),
        LONGEST_NAME_BYTES - suffix.len(),
    )));
    wanted.push(&suffix);
    let mut reserving = false;
    let mut number = 1u32;
    loop {
        let into = if number == 1 {
            folder.join(&wanted)
        } else {
            folder.join(numbered(&wanted, number))
        };
        let landing = if reserving {
            moved_into_reserved(part, &into)?
        } else {
            moved_without_replacing(part, &into)?
        };
        match landing {
            Landing::Landed => return Ok(into),
            Landing::Taken => number += 1,
            Landing::Unsupported => reserving = true,
        }
    }
}

fn moved_without_replacing(part: &Path, into: &Path) -> io::Result<Landing> {
    match rustix::fs::renameat_with(CWD, part, CWD, into, RenameFlags::NOREPLACE) {
        Ok(()) => Ok(Landing::Landed),
        Err(Errno::EXIST) => Ok(Landing::Taken),
        Err(Errno::INVAL | Errno::NOSYS | Errno::OPNOTSUPP) => Ok(Landing::Unsupported),
        Err(errno) => Err(errno.into()),
    }
}

fn moved_into_reserved(part: &Path, into: &Path) -> io::Result<Landing> {
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(into)
    {
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => return Ok(Landing::Taken),
        Err(error) => return Err(error),
    }
    std::fs::rename(part, into).inspect_err(|_| {
        if let Err(error) = std::fs::remove_file(into) {
            log::debug!("{}: {error}", into.display());
        }
    })?;
    Ok(Landing::Landed)
}

async fn kept_original(url: &str) -> Option<PathBuf> {
    let url = url.to_string();
    tokio::task::spawn_blocking(move || kept_favourites::newest_of(&url, &wallpaper_dir()))
        .await
        .ok()
        .flatten()
}

fn stem_of_url(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let file = file_uri::percent_decode_lossy(path.rsplit('/').next().unwrap_or(path));
    let stem = file
        .rsplit_once('.')
        .map_or(file.as_str(), |(stem, _)| stem);
    let stem = stem.replace(['/', '\0'], " ");
    let stem = stem.trim_start_matches('.').trim();
    if stem.is_empty() {
        UNNAMED_STEM.to_string()
    } else {
        stem.to_string()
    }
}

async fn stale_parts_removed(folder: &Path) {
    let Ok(mut entries) = tokio::fs::read_dir(folder).await else {
        return;
    };
    while let Ok(Some(entry)) = entries.next_entry().await {
        let name = entry.file_name();
        let is_part = name
            .to_str()
            .is_some_and(|name| name.starts_with(PART_PREFIX) && name.ends_with(PART_SUFFIX));
        if is_part && is_stale(&entry).await {
            removed(&entry.path()).await;
        }
    }
}

async fn is_stale(entry: &tokio::fs::DirEntry) -> bool {
    entry
        .metadata()
        .await
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|modified| SystemTime::now().duration_since(modified).ok())
        .is_some_and(|age| age > SAVE_TIMEOUT)
}

fn failed(path: &Path, error: &io::Error) -> CmdError {
    CmdError::new("failed", format!("{}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_picture_is_named_after_its_file_in_the_url() {
        assert_eq!(
            stem_of_url("https://example.org/walls/a%20lake.jpg?raw=1"),
            "a lake"
        );
        assert_eq!(stem_of_url("https://example.org/"), UNNAMED_STEM);
        assert_eq!(stem_of_url("https://example.org/.hidden.png"), "hidden");
        assert_eq!(stem_of_url("https://example.org/up%2Fout.png"), "up out");
    }

    #[test]
    fn a_picture_lands_beside_one_of_its_name_without_replacing_it() {
        let folder =
            std::env::temp_dir().join(format!("smoothie-saving-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let part = folder.join("picture.part");

        std::fs::write(&part, "first").unwrap();
        let first = landed_under_free_name(&part, &folder, "lake", "jpg").unwrap();
        std::fs::write(&part, "second").unwrap();
        let second = landed_under_free_name(&part, &folder, "lake", "jpg").unwrap();
        std::fs::write(&part, "long").unwrap();
        let long = landed_under_free_name(&part, &folder, &"日".repeat(100), "png").unwrap();

        assert_eq!(first, folder.join("lake.jpg"));
        assert_eq!(second, folder.join("lake 2.jpg"));
        assert_eq!(std::fs::read_to_string(&first).unwrap(), "first");
        assert_eq!(std::fs::read_to_string(&second).unwrap(), "second");
        assert!(long.file_name().unwrap().len() <= LONGEST_NAME_BYTES);
        assert!(!part.exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
