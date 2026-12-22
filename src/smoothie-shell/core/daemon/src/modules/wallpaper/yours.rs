use std::fs;
use std::io;
use std::io::Read;
use std::path::{Path, PathBuf};

use sha1::{Digest, Sha1};
use smoothie_fetch::http;

use super::names::picture_name;
use super::setting::{picture_extension, removed};
use super::state::{file_origin, wallpaper_dir};
use crate::mailbox::CmdError;
use crate::modules::theme::settings_file::{
    self, SettingsError, Update, WhenMissing, YOURS, YourPicture, your_pictures_entry,
};
use crate::modules::theme::trial::{Mode, SettingsFiles};

const YOURS_FOLDER: &str = "yours";
const WALLPAPER_TABLE: &str = "wallpaper";
const HASHED_CHUNK_BYTES: usize = 64 * 1024;

#[must_use]
pub(super) fn yours_dir() -> PathBuf {
    wallpaper_dir().join(YOURS_FOLDER)
}

#[must_use]
pub(super) fn is_kept_copy(path: &Path) -> bool {
    path.parent() == Some(yours_dir().as_path())
}

pub(super) async fn kept(
    chosen: &Path,
    listed: &[YourPicture],
    stamp: i64,
) -> Result<YourPicture, CmdError> {
    let path = if is_kept_copy(chosen) {
        chosen.to_path_buf()
    } else {
        copied_in(chosen, stamp).await?
    };
    Ok(listed_or_new(listed, path, chosen))
}

fn listed_or_new(listed: &[YourPicture], path: PathBuf, chosen: &Path) -> YourPicture {
    listed
        .iter()
        .find(|picture| picture.path == path)
        .cloned()
        .unwrap_or_else(|| YourPicture {
            path,
            name: name_of_file(chosen),
            strength: None,
        })
}

fn name_of_file(path: &Path) -> String {
    picture_name(&path.display().to_string())
}

async fn copied_in(chosen: &Path, stamp: i64) -> Result<PathBuf, CmdError> {
    let extension = picture_extension(chosen).await?;
    let hashed = chosen.to_path_buf();
    let sha = tokio::task::spawn_blocking(move || content_sha1(&hashed))
        .await
        .map_err(|error| CmdError::new("internal", error.to_string()))?
        .map_err(|error| CmdError::new("failed", format!("{}: {error}", chosen.display())))?;
    let folder = yours_dir();
    let kept = folder.join(format!("{sha}.{extension}"));
    if tokio::fs::try_exists(&kept).await.unwrap_or(false) {
        return Ok(kept);
    }
    tokio::fs::create_dir_all(&folder)
        .await
        .map_err(|error| CmdError::new("failed", format!("{}: {error}", folder.display())))?;
    let part = folder.join(format!("{stamp}.part"));
    let copied = match tokio::fs::copy(chosen, &part).await {
        Ok(_) => tokio::fs::rename(&part, &kept).await,
        Err(error) => Err(error),
    };
    if let Err(error) = copied {
        removed(&part).await;
        return Err(CmdError::new(
            "failed",
            format!("{}: {error}", chosen.display()),
        ));
    }
    Ok(kept)
}

fn content_sha1(file: &Path) -> io::Result<String> {
    let mut reader = fs::File::open(file)?;
    let mut hasher = Sha1::new();
    let mut chunk = vec![0; HASHED_CHUNK_BYTES];
    loop {
        let read = reader.read(&mut chunk)?;
        if read == 0 {
            return Ok(http::hex(&hasher.finalize()));
        }
        hasher.update(&chunk[..read]);
    }
}

pub(super) async fn put_first(
    files: &SettingsFiles,
    mode: Mode,
    picture: YourPicture,
) -> Result<(), CmdError> {
    lists_changed(files, mode, move |pictures| {
        pictures.retain(|listed| listed.path != picture.path);
        if picture.path.is_file() {
            pictures.insert(0, picture.clone());
        }
    })
    .await
    .map(drop)
}

pub(super) async fn strength_kept(
    files: &SettingsFiles,
    mode: Mode,
    origin: String,
    strength: f64,
) -> Result<(), CmdError> {
    lists_changed(files, mode, move |pictures| {
        for picture in pictures.iter_mut() {
            if file_origin(&picture.path) == origin {
                picture.strength = Some(strength);
            }
        }
    })
    .await
    .map(drop)
}

pub(super) async fn forgotten(files: &SettingsFiles, path: &Path) -> Result<(), CmdError> {
    let forgotten = path.to_path_buf();
    lists_changed(files, Mode::Save, move |pictures| {
        pictures.retain(|listed| listed.path != forgotten);
        if let Err(error) = fs::remove_file(&forgotten)
            && error.kind() != io::ErrorKind::NotFound
        {
            log::debug!("{}: {error}", forgotten.display());
        }
    })
    .await
    .map(drop)
}

async fn lists_changed(
    files: &SettingsFiles,
    mode: Mode,
    change: impl Fn(&mut Vec<YourPicture>) + Send + 'static,
) -> Result<bool, CmdError> {
    let files = files.clone();
    tokio::task::spawn_blocking(move || lists_edited(&files, mode, &change))
        .await
        .map_err(|error| CmdError::new("internal", error.to_string()))?
        .map_err(|error| CmdError::new("failed", error.to_string()))
}

fn lists_edited(
    files: &SettingsFiles,
    mode: Mode,
    change: &dyn Fn(&mut Vec<YourPicture>),
) -> Result<bool, SettingsError> {
    let written_to = match mode {
        Mode::Save => vec![files.saved.as_path(), files.trial.as_path()],
        Mode::Try => vec![files.trial.as_path()],
    };
    let mut changed = false;
    for path in written_to {
        let edited =
            settings_file::edited_from(path, WhenMissing::Leave, WALLPAPER_TABLE, |before| {
                if before.wallpaper.yours_unreadable {
                    return None;
                }
                let listed = &before.wallpaper.yours;
                let mut pictures = listed.clone();
                change(&mut pictures);
                (pictures != *listed).then(|| vec![(YOURS, your_pictures_entry(&pictures))])
            })?;
        changed |= matches!(edited, Update::Written(_));
    }
    Ok(changed)
}

#[must_use]
pub(super) fn is_listed(files: &SettingsFiles, file: &Path) -> bool {
    let lists = |path: &Path| {
        settings_file::read_settings(path).map_or(true, |settings| {
            let wallpaper = settings.wallpaper;
            wallpaper.yours_unreadable || wallpaper.yours.iter().any(|picture| picture.path == file)
        })
    };
    lists(&files.saved) || (files.trying() && lists(&files.trial))
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::process;

    use super::*;

    #[test]
    fn the_same_content_hashes_alike_whatever_the_file_is_called() {
        let folder = env::temp_dir().join(format!("smoothie-wallpaper-yours-{}", process::id()));
        fs::remove_dir_all(&folder).ok();
        fs::create_dir_all(&folder).unwrap();
        let bytes = vec![7_u8; HASHED_CHUNK_BYTES * 2 + 3];
        for name in ["a.png", "b.png"] {
            fs::write(folder.join(name), &bytes).unwrap();
        }
        fs::write(folder.join("c.png"), b"other").unwrap();
        let sha = |name: &str| content_sha1(&folder.join(name)).unwrap();
        let (first, second, other) = (sha("a.png"), sha("b.png"), sha("c.png"));
        fs::remove_dir_all(&folder).ok();
        assert_eq!(first, second);
        assert_ne!(first, other);
        assert_eq!(first, http::hex(&Sha1::digest(&bytes)));
    }

    fn picture(path: &str, strength: Option<f64>) -> YourPicture {
        YourPicture {
            path: PathBuf::from(path),
            name: "lake".into(),
            strength,
        }
    }

    #[test]
    fn a_listed_copy_keeps_its_name_and_strength() {
        let listed = [picture("/w/yours/a.jpg", Some(0.4))];
        let found = listed_or_new(
            &listed,
            PathBuf::from("/w/yours/a.jpg"),
            Path::new("/p/x.jpg"),
        );
        assert_eq!(found, listed[0]);
    }

    #[test]
    fn an_unlisted_copy_is_named_after_the_chosen_file_with_no_strength() {
        let found = listed_or_new(
            &[],
            PathBuf::from("/w/yours/b.jpg"),
            Path::new("/p/dunes.jpg"),
        );
        assert_eq!(found.path, PathBuf::from("/w/yours/b.jpg"));
        assert_eq!(found.name, name_of_file(Path::new("/p/dunes.jpg")));
        assert_eq!(found.strength, None);
    }
}
