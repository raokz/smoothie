use std::fs::File;
use std::io;
use std::io::Read;
use std::io::Seek;
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::process;
use std::time::Duration;

use rustix::fs::MemfdFlags;
use rustix::fs::SealFlags;
use sha2::Digest;
use sha2::Sha256;
use smoothie_fetch::download;
use smoothie_fetch::download::DownloadError;
use smoothie_fetch::http;
use thiserror::Error;
use tokio::sync::watch;

use crate::firmware::install::target::InstallTarget;

const MEMORY_FILE_NAME: &str = "smoothie-store-firmware";
const HASH_CHUNK_BYTES: usize = 64 * 1024;
const TIME_BEFORE_ANY_BYTE: Duration = Duration::from_mins(2);
const SLOWEST_BYTES_PER_SECOND: u64 = 128 * 1024;

#[derive(Debug, Error)]
pub(super) enum DownloadFailure {
    #[error("making the in-memory file: {0}")]
    MemoryFile(io::Error),
    #[error("{0}")]
    Fetch(DownloadError),
}

pub(super) struct ReleaseFile {
    file: File,
}

pub(super) struct SealedRelease {
    file: File,
}

impl ReleaseFile {
    pub(super) fn made() -> Result<ReleaseFile, DownloadFailure> {
        let memory_file = rustix::fs::memfd_create(
            MEMORY_FILE_NAME,
            MemfdFlags::ALLOW_SEALING | MemfdFlags::CLOEXEC,
        )
        .map_err(|error| DownloadFailure::MemoryFile(error.into()))?;
        Ok(ReleaseFile {
            file: File::from(memory_file),
        })
    }

    pub(super) fn path_for_curl(&self) -> PathBuf {
        PathBuf::from(format!(
            "/proc/{}/fd/{}",
            process::id(),
            self.file.as_raw_fd()
        ))
    }

    pub(super) async fn fetched(
        &self,
        target: &InstallTarget,
        bytes_arrived: &watch::Sender<u64>,
    ) -> Result<(), DownloadFailure> {
        let into = self.path_for_curl();
        let most_bytes = target.most_bytes();
        let mut failure = DownloadError::Failed;
        for location in &target.locations {
            let answer = download::downloaded_reporting(
                location,
                &into,
                most_bytes,
                time_cap(most_bytes),
                Some(bytes_arrived),
            )
            .await;
            match answer {
                Ok(()) => return Ok(()),
                Err(error) => failure = error,
            }
        }
        Err(DownloadFailure::Fetch(failure))
    }

    pub(super) fn sealed(self) -> io::Result<SealedRelease> {
        let seals = SealFlags::WRITE | SealFlags::SHRINK | SealFlags::GROW | SealFlags::SEAL;
        rustix::fs::fcntl_add_seals(&self.file, seals)?;
        Ok(SealedRelease { file: self.file })
    }
}

impl SealedRelease {
    pub(super) fn matches_checksum(&mut self, sha256: &str) -> io::Result<bool> {
        matches_checksum(&mut self.file, sha256)
    }

    #[must_use]
    pub(super) fn as_file(&self) -> &File {
        &self.file
    }
}

#[must_use]
pub(super) fn time_cap(size: u64) -> Duration {
    TIME_BEFORE_ANY_BYTE + Duration::from_secs(size.div_ceil(SLOWEST_BYTES_PER_SECOND))
}

fn matches_checksum(file: &mut File, sha256: &str) -> io::Result<bool> {
    let mut hasher = Sha256::new();
    let mut chunk = vec![0; HASH_CHUNK_BYTES];
    loop {
        let read = file.read(&mut chunk)?;
        if read == 0 {
            break;
        }
        hasher.update(&chunk[..read]);
    }
    file.rewind()?;
    Ok(http::hex(&hasher.finalize()).eq_ignore_ascii_case(sha256))
}
