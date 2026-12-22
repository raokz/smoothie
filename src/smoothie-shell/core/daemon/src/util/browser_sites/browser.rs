use std::path::Path;
use std::path::PathBuf;

use tokio::fs;

use crate::util::process_stat;
use crate::util::xdg;

const SOCKETS_FOLDER: &str = "smoothie-browser";
const SOCKET_SUFFIX: &str = ".sock";

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Browser {
    pub pid: u32,
    pub socket: PathBuf,
}

impl Browser {
    pub async fn of_process(pid: u32) -> Option<Browser> {
        let folders = browser_folders(&sockets_folder()).await;
        if folders.is_empty() {
            return None;
        }
        let program = program_of(pid).await?;
        for ancestor in process_stat::lineage(pid) {
            if program_of(ancestor.pid).await.as_ref() != Some(&program) {
                return None;
            }
            if let Some(socket) = socket_among(&folders, ancestor.pid).await {
                return Some(Browser {
                    pid: ancestor.pid,
                    socket,
                });
            }
        }
        None
    }
}

#[must_use]
pub fn sockets_folder() -> PathBuf {
    xdg::runtime().join(SOCKETS_FOLDER)
}

fn socket_name(pid: u32) -> String {
    format!("{pid}{SOCKET_SUFFIX}")
}

fn pid_of_socket(name: &str) -> Option<u32> {
    name.strip_suffix(SOCKET_SUFFIX)?.parse().ok()
}

pub async fn socket_of(sockets: &Path, pid: u32) -> Option<PathBuf> {
    socket_among(&browser_folders(sockets).await, pid).await
}

pub async fn browser_sockets(sockets: &Path) -> Vec<(String, u32, PathBuf)> {
    let mut found = Vec::new();
    for folder in browser_folders(sockets).await {
        let Some(browser) = folder.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let browser = browser.to_string();
        let Ok(mut entries) = fs::read_dir(&folder).await else {
            continue;
        };
        while let Ok(Some(entry)) = entries.next_entry().await {
            let socket = entry.path();
            let pid = socket
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(pid_of_socket);
            if let Some(pid) = pid {
                found.push((browser.clone(), pid, socket));
            }
        }
    }
    found
}

async fn socket_among(folders: &[PathBuf], pid: u32) -> Option<PathBuf> {
    let name = socket_name(pid);
    for folder in folders {
        let socket = folder.join(&name);
        if fs::try_exists(&socket).await.unwrap_or(false) {
            return Some(socket);
        }
    }
    None
}

async fn browser_folders(sockets: &Path) -> Vec<PathBuf> {
    let mut folders = Vec::new();
    let Ok(mut entries) = fs::read_dir(sockets).await else {
        return folders;
    };
    while let Ok(Some(entry)) = entries.next_entry().await {
        folders.push(entry.path());
    }
    folders
}

async fn program_of(pid: u32) -> Option<PathBuf> {
    fs::read_link(format!("/proc/{pid}/exe")).await.ok()
}
