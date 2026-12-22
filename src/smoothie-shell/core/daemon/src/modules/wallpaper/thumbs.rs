use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use serde_json::{Value, json};
use sha1::{Digest, Sha1};
use tokio::sync::Semaphore;
use tokio::task::{Id, JoinError, JoinSet};

use super::download;
use super::names;
use super::recolouring;
use super::repo_listings::RepoListings;
use super::scheme_collections::SchemeCollections;
use super::shipped::Shipped;
use crate::mailbox::{Cmd, CmdError, Reply};
use crate::modules::theme::schemes;
use crate::util::recently_used;
use crate::util::xdg;
use smoothie_fetch::download as plain_download;
use smoothie_fetch::http;
use smoothie_wallpaper_collections::{
    BlobSha, MadeAhead, THUMB_EXTENSION, THUMB_HEIGHT, THUMB_WIDTH,
};

const DOWNLOADS_AT_ONCE: usize = 8;
const SHRINKS_AT_ONCE: usize = 2;
const WEB: &str = "https://";
const MADE_AHEAD_MAX_BYTES: u64 = 512 * 1024;
const SHIPPED_PREFIX: &str = "shipped-";

pub(super) enum Named {
    Listed {
        asked: Asked,
        blob_sha: Result<Option<BlobSha>, CmdError>,
    },
    Shipped {
        reply: Reply,
        thumb: Result<ShippedThumb, CmdError>,
    },
}

pub(super) struct Asked {
    url: String,
    reply: Reply,
}

pub(super) struct ShippedThumb {
    picture: PathBuf,
    name: String,
}

enum Picture {
    Web {
        url: String,
        made_ahead: Option<MadeAhead>,
    },
    OnDisk(PathBuf),
}

struct Wanted {
    picture: Picture,
    name: String,
}

pub(super) struct Thumbs {
    asked: HashMap<String, Vec<Reply>>,
    queue: VecDeque<Wanted>,
    pub(super) running: JoinSet<Result<PathBuf, CmdError>>,
    name_of_task: HashMap<Id, String>,
    pub(super) naming: JoinSet<Named>,
    shrink_turns: Arc<Semaphore>,
}

#[must_use]
fn thumbs_dir() -> PathBuf {
    xdg::cache().join("smoothie/wallpapers/thumbs")
}

#[must_use]
fn thumb_name(url: &str, blob_sha: Option<&BlobSha>) -> String {
    let of_url = http::hex(&Sha1::digest(url.as_bytes()));
    match blob_sha {
        Some(blob_sha) => format!("{of_url}-{blob_sha}"),
        None => of_url,
    }
}

#[must_use]
fn path_answer(path: &Path) -> Value {
    json!({"path": path})
}

impl Default for Thumbs {
    fn default() -> Thumbs {
        Thumbs {
            asked: HashMap::new(),
            queue: VecDeque::new(),
            running: JoinSet::new(),
            name_of_task: HashMap::new(),
            naming: JoinSet::new(),
            shrink_turns: Arc::new(Semaphore::new(SHRINKS_AT_ONCE)),
        }
    }
}

fn shipped_thumb(source: Option<&Path>, scheme: &str) -> Result<ShippedThumb, CmdError> {
    let source =
        source.ok_or_else(|| CmdError::unavailable("the theme folder isn't there".into()))?;
    let shipped = Shipped::of_scheme(source, scheme)
        .ok_or_else(|| CmdError::not_found(format!("{scheme} ships no wallpaper")))?;
    let meta = fs::metadata(&shipped.picture)
        .map_err(|error| CmdError::new("failed", format!("{}: {error}", shipped.origin)))?;
    let changed_at = meta
        .modified()
        .ok()
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
        .unwrap_or_default();
    let version = format!(
        "{}\n{}\n{}",
        shipped.origin,
        meta.len(),
        changed_at.as_nanos()
    );
    let name = format!(
        "{SHIPPED_PREFIX}{}",
        http::hex(&Sha1::digest(version.as_bytes()))
    );
    Ok(ShippedThumb {
        picture: shipped.picture,
        name,
    })
}

impl Thumbs {
    pub(super) fn ask(
        &mut self,
        cmd: Cmd,
        listings: &Arc<RepoListings>,
        source: Option<&Arc<Path>>,
    ) {
        if let Some(scheme) = cmd.args.get("scheme") {
            return self.shipped_asked(scheme, cmd.reply, source);
        }
        let Some(url) = cmd
            .args
            .get("url")
            .and_then(Value::as_str)
            .filter(|url| url.starts_with(WEB))
            .map(str::to_owned)
        else {
            return cmd
                .reply
                .err(CmdError::bad_request("url: an https address".into()));
        };
        let asked = Asked {
            url,
            reply: cmd.reply,
        };
        let listings = Arc::clone(listings);
        self.naming.spawn(async move {
            let blob_sha = listings.sha_of(&asked.url).await;
            Named::Listed { asked, blob_sha }
        });
    }

    fn shipped_asked(&mut self, scheme: &Value, reply: Reply, source: Option<&Arc<Path>>) {
        let Some(scheme) = scheme
            .as_str()
            .filter(|scheme| schemes::is_scheme_id(scheme))
            .map(str::to_owned)
        else {
            return reply.err(CmdError::bad_request("scheme: a scheme id".into()));
        };
        let source = source.map(Arc::clone);
        self.naming.spawn(async move {
            let found =
                tokio::task::spawn_blocking(move || shipped_thumb(source.as_deref(), &scheme))
                    .await;
            let thumb =
                found.unwrap_or_else(|error| Err(CmdError::new("internal", error.to_string())));
            Named::Shipped { reply, thumb }
        });
    }

    pub(super) fn named(
        &mut self,
        task: Result<Named, JoinError>,
        scheme_collections: &SchemeCollections,
    ) {
        let named = match task {
            Ok(named) => named,
            Err(error) => {
                log::warn!("naming a thumbnail: {error}");
                return;
            }
        };
        match named {
            Named::Listed {
                asked,
                blob_sha: Ok(blob_sha),
            } => self.listed_wanted(asked, blob_sha, scheme_collections),
            Named::Shipped {
                reply,
                thumb: Ok(thumb),
            } => self.wanted(
                reply,
                Wanted {
                    picture: Picture::OnDisk(thumb.picture),
                    name: thumb.name,
                },
            ),
            Named::Listed {
                asked,
                blob_sha: Err(error),
            } => asked.reply.err(error),
            Named::Shipped {
                reply,
                thumb: Err(error),
            } => reply.err(error),
        }
    }

    fn listed_wanted(
        &mut self,
        asked: Asked,
        blob_sha: Option<BlobSha>,
        scheme_collections: &SchemeCollections,
    ) {
        let name = thumb_name(&asked.url, blob_sha.as_ref());
        let made_ahead = blob_sha
            .filter(|_| scheme_collections.offers_by_default(&names::origin_of_url(&asked.url)))
            .map(MadeAhead::for_blob);
        let picture = Picture::Web {
            url: asked.url,
            made_ahead,
        };
        self.wanted(asked.reply, Wanted { picture, name });
    }

    fn wanted(&mut self, reply: Reply, wanted: Wanted) {
        let kept = thumbs_dir().join(format!("{}.{THUMB_EXTENSION}", wanted.name));
        if recently_used::touched(&kept) {
            return reply.ok(path_answer(&kept));
        }
        if let Some(waiting) = self.asked.get_mut(&wanted.name) {
            waiting.push(reply);
            return;
        }
        self.asked.insert(wanted.name.clone(), vec![reply]);
        self.queue.push_back(wanted);
        self.start_more();
    }

    fn start_more(&mut self) {
        while self.running.len() < DOWNLOADS_AT_ONCE {
            let Some(wanted) = self.queue.pop_front() else {
                return;
            };
            let name = wanted.name.clone();
            let shrink_turns = Arc::clone(&self.shrink_turns);
            let task = self
                .running
                .spawn(async move { made(&wanted, &shrink_turns).await });
            self.name_of_task.insert(task.id(), name);
        }
    }

    pub(super) fn reaped(&mut self, task: Result<(Id, Result<PathBuf, CmdError>), JoinError>) {
        let (task, answer) = match task {
            Ok((task, thumb)) => (task, thumb.map(|thumb| path_answer(&thumb))),
            Err(error) => {
                log::warn!("a thumbnail's task: {error}");
                let ended = CmdError::new("internal", "the thumbnail's task ended".into());
                (error.id(), Err(ended))
            }
        };
        let waiting = self
            .name_of_task
            .remove(&task)
            .and_then(|name| self.asked.remove(&name));
        for reply in waiting.unwrap_or_default() {
            reply.send(answer.clone());
        }
        self.start_more();
    }
}

async fn fetched_made_ahead(made_ahead: Option<&MadeAhead>, into: &Path) -> bool {
    let Some(made_ahead) = made_ahead else {
        return false;
    };
    plain_download::downloaded(&made_ahead.url(), into, MADE_AHEAD_MAX_BYTES)
        .await
        .is_ok()
}

async fn covering_shrunk(
    picture: &Path,
    into: PathBuf,
    shrink_turns: &Semaphore,
) -> Result<PathBuf, CmdError> {
    let cover = format!("{THUMB_WIDTH}x{THUMB_HEIGHT}");
    let _shrink_turn = shrink_turns.acquire().await;
    recolouring::shrunk(picture, into, &cover).await
}

async fn shrunk_here(
    url: &str,
    download: &Path,
    into: PathBuf,
    shrink_turns: &Semaphore,
) -> Result<PathBuf, CmdError> {
    let fetched = download::downloaded(url, download).await;
    let shrunk = match fetched {
        Ok(()) => covering_shrunk(download, into, shrink_turns).await,
        Err(error) => Err(error),
    };
    if let Err(error) = tokio::fs::remove_file(download).await {
        log::debug!("{}: {error}", download.display());
    }
    shrunk
}

async fn made(wanted: &Wanted, shrink_turns: &Semaphore) -> Result<PathBuf, CmdError> {
    let folder = thumbs_dir();
    tokio::fs::create_dir_all(&folder)
        .await
        .map_err(|error| CmdError::new("failed", format!("{}: {error}", folder.display())))?;
    let name = &wanted.name;
    let download = folder.join(format!("{name}.download"));
    let shrinking = folder.join(format!("{name}.shrinking"));
    let kept = folder.join(format!("{name}.{THUMB_EXTENSION}"));
    let shrunk = match &wanted.picture {
        Picture::Web { url, made_ahead } => {
            if fetched_made_ahead(made_ahead.as_ref(), &shrinking).await {
                shrinking
            } else {
                shrunk_here(url, &download, shrinking, shrink_turns).await?
            }
        }
        Picture::OnDisk(picture) => covering_shrunk(picture, shrinking, shrink_turns).await?,
    };
    tokio::fs::rename(&shrunk, &kept)
        .await
        .map_err(|error| CmdError::new("failed", error.to_string()))?;
    Ok(kept)
}
