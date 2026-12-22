use std::cmp::Reverse;
use std::fs::File;
use std::io;
use std::io::BufRead;
use std::io::BufReader;
use std::path::Path;
use std::path::PathBuf;
use std::time::SystemTime;

use smoothie_pacman::DamagedArchive;
use thiserror::Error;

use super::desc::{self, DamagedDesc, Span, TextPool};

const PACMAN_CONF_TOOL: &str = "pacman-conf";
const READ_BUFFER_BYTES: usize = 64 * 1024;

#[derive(Clone, Copy, Debug)]
pub(crate) struct SyncPackage<'db> {
    pub(crate) repo: &'db str,
    pub(crate) name: &'db str,
    pub(crate) version: &'db str,
    pub(crate) summary: &'db str,
    pub(crate) download_size: u64,
    pub(crate) installed_size: u64,
    pub(crate) built: u64,
    pub(crate) provides: &'db str,
    pub(crate) conflicts: &'db str,
    pub(crate) groups: &'db str,
}

struct SyncRecord {
    name: Span,
    version: Span,
    summary: Span,
    download_size: u64,
    installed_size: u64,
    built: u64,
    provides: Span,
    conflicts: Span,
    groups: Span,
}

#[derive(Debug, Error)]
pub(crate) enum DamagedSyncDb {
    #[error(transparent)]
    Read(#[from] io::Error),
    #[error(transparent)]
    Archive(#[from] DamagedArchive),
    #[error("a package's desc: {0}")]
    Desc(#[from] DamagedDesc),
}

#[derive(Debug, Error)]
#[error("reading {}: {source}", path.display())]
pub(crate) struct SyncDbError {
    path: PathBuf,
    source: DamagedSyncDb,
}

pub(crate) struct SyncDb {
    repo: String,
    text: TextPool,
    records: Vec<SyncRecord>,
}

impl SyncDb {
    pub(crate) fn read(path: &Path, repo: &str) -> Result<SyncDb, SyncDbError> {
        let failed = |source: DamagedSyncDb| SyncDbError {
            path: path.to_owned(),
            source,
        };
        let file = File::open(path).map_err(|error| failed(error.into()))?;
        SyncDb::from_archive(repo, BufReader::with_capacity(READ_BUFFER_BYTES, file))
            .map_err(failed)
    }

    pub(super) fn from_archive(repo: &str, archive: impl BufRead) -> Result<SyncDb, DamagedSyncDb> {
        let mut db = SyncDb {
            repo: repo.to_owned(),
            text: TextPool::default(),
            records: Vec::new(),
        };
        smoothie_pacman::for_each_desc(archive, |desc| -> Result<(), DamagedSyncDb> {
            let record = sync_record(desc, &mut db.text)?;
            db.records.push(record);
            Ok(())
        })?;
        let text = &db.text;
        db.records
            .sort_unstable_by(|left, right| text.text(left.name).cmp(text.text(right.name)));
        db.text.shrink_to_fit();
        Ok(db)
    }

    #[must_use]
    pub(crate) fn package(&self, name: &str) -> Option<SyncPackage<'_>> {
        let index = self
            .records
            .binary_search_by(|record| self.text.text(record.name).cmp(name))
            .ok()?;
        Some(self.view(&self.records[index]))
    }

    pub(crate) fn packages(&self) -> impl Iterator<Item = SyncPackage<'_>> {
        self.records.iter().map(|record| self.view(record))
    }

    fn view(&self, record: &SyncRecord) -> SyncPackage<'_> {
        SyncPackage {
            repo: &self.repo,
            name: self.text.text(record.name),
            version: self.text.text(record.version),
            summary: self.text.text(record.summary),
            download_size: record.download_size,
            installed_size: record.installed_size,
            built: record.built,
            provides: self.text.text(record.provides),
            conflicts: self.text.text(record.conflicts),
            groups: self.text.text(record.groups),
        }
    }
}

pub(super) fn read_configured_repos(folders: &[PathBuf]) -> Result<Vec<SyncDb>, SyncDbError> {
    let repos = smoothie_pacman::configured_repos().map_err(|error| SyncDbError {
        path: PathBuf::from(PACMAN_CONF_TOOL),
        source: error.into(),
    })?;
    let mut dbs = Vec::new();
    for repo in &repos {
        dbs.extend(newest_readable(folders, repo));
    }
    Ok(dbs)
}

fn newest_readable(folders: &[PathBuf], repo: &str) -> Option<SyncDb> {
    db_files_newest_first(folders, repo)
        .iter()
        .find_map(|path| {
            SyncDb::read(path, repo)
                .inspect_err(|error| log::warn!("leaving out a list of {repo}: {error}"))
                .ok()
        })
}

fn db_files_newest_first(folders: &[PathBuf], repo: &str) -> Vec<PathBuf> {
    let mut files: Vec<(SystemTime, PathBuf)> = folders
        .iter()
        .filter_map(|folder| {
            let path = smoothie_pacman::db_file(folder, repo);
            let changed = path.metadata().and_then(|file| file.modified()).ok()?;
            Some((changed, path))
        })
        .collect();
    files.sort_by_key(|(changed, _)| Reverse(*changed));
    files.into_iter().map(|(_, path)| path).collect()
}

fn sync_record(desc: &str, text: &mut TextPool) -> Result<SyncRecord, DamagedDesc> {
    let mut name = None;
    let mut version = None;
    let mut summary = Span::default();
    let mut download_size = 0;
    let mut installed_size = 0;
    let mut built = 0;
    let mut provides = Span::default();
    let mut conflicts = Span::default();
    let mut groups = Span::default();
    for section in desc::sections(desc) {
        match section.key {
            "NAME" => name = Some(text.keep(section.value)),
            "VERSION" => version = Some(text.keep(section.value)),
            "DESC" => summary = text.keep(section.value),
            "CSIZE" => download_size = section.number()?,
            "ISIZE" => installed_size = section.number()?,
            "BUILDDATE" => built = section.number()?,
            "PROVIDES" => provides = text.keep(section.value),
            "CONFLICTS" => conflicts = text.keep(section.value),
            "GROUPS" => groups = text.keep(section.value),
            _ => {}
        }
    }
    Ok(SyncRecord {
        name: name.ok_or_else(|| desc::missing("NAME"))?,
        version: version.ok_or_else(|| desc::missing("VERSION"))?,
        summary,
        download_size,
        installed_size,
        built,
        provides,
        conflicts,
        groups,
    })
}

#[cfg(test)]
pub(super) mod tests {
    use std::env;
    use std::fs;
    use std::io::Read;
    use std::io::Write;
    use std::process;
    use std::time::Duration;

    use flate2::Compression as GzipLevel;
    use flate2::write::GzEncoder;
    use ruzstd::encoding::CompressionLevel;
    use smoothie_pacman::fixtures;

    use super::*;

    pub(crate) const FIREFOX_SYNC_DESC: &str = "%FILENAME%\nfirefox-146.0-1-x86_64.pkg.tar.zst\n\n\
        %NAME%\nfirefox\n\n%VERSION%\n146.0-1\n\n%DESC%\nFast, Private & Safe Web Browser\n\n\
        %CSIZE%\n80000000\n\n%ISIZE%\n260000000\n\n%BUILDDATE%\n1765000000\n\n%PROVIDES%\nwebbrowser\n\n\
        %DEPENDS%\ngtk3\nlibxt\nnss\n\n";
    const ACL_SYNC_DESC: &str = "%NAME%\nacl\n\n%VERSION%\n2.4.0-1\n\n%CSIZE%\n150821\n\n";
    const TAR_BLOCK_BYTES: usize = 512;

    pub(crate) fn tar_gz(descs: &[(&str, &str)]) -> Vec<u8> {
        let mut gzip = GzEncoder::new(Vec::new(), GzipLevel::fast());
        gzip.write_all(&fixtures::desc_tar(descs)).unwrap();
        gzip.finish().unwrap()
    }

    #[test]
    fn reads_a_gzipped_sync_db_sorted_by_name() {
        let archive = tar_gz(&[
            ("firefox-146.0-1", FIREFOX_SYNC_DESC),
            ("acl-2.4.0-1", ACL_SYNC_DESC),
        ]);
        let db = SyncDb::from_archive("extra", archive.as_slice()).unwrap();

        let names: Vec<&str> = db.packages().map(|package| package.name).collect();
        assert_eq!(names, ["acl", "firefox"]);
        let firefox = db.package("firefox").unwrap();
        assert_eq!(firefox.repo, "extra");
        assert_eq!(firefox.version, "146.0-1");
        assert_eq!(firefox.summary, "Fast, Private & Safe Web Browser");
        assert_eq!(firefox.download_size, 80_000_000);
        assert_eq!(firefox.built, 1_765_000_000);
        assert_eq!(db.package("acl").unwrap().built, 0);
        assert_eq!(db.package("acl").unwrap().summary, "");
    }

    #[test]
    fn a_zstd_sync_db_reads_the_same() {
        let tar = fixtures::desc_tar(&[("firefox-146.0-1", FIREFOX_SYNC_DESC)]);
        let archive = ruzstd::encoding::compress_to_vec(&tar[..], CompressionLevel::Fastest);
        let db = SyncDb::from_archive("extra", archive.as_slice()).unwrap();
        assert_eq!(db.package("firefox").unwrap().installed_size, 260_000_000);
    }

    #[test]
    fn a_cut_off_archive_is_an_error() {
        let archive = tar_gz(&[("acl-2.4.0-1", ACL_SYNC_DESC)]);
        let mut tar = Vec::new();
        flate2::read::GzDecoder::new(archive.as_slice())
            .read_to_end(&mut tar)
            .unwrap();
        tar.truncate(TAR_BLOCK_BYTES * 2);
        assert!(SyncDb::from_archive("core", tar.as_slice()).is_err());
    }

    #[test]
    fn a_newer_list_that_does_not_read_gives_way_to_the_older() {
        let root = env::temp_dir().join(format!("smoothie-store-lists-{}", process::id()));
        let folders = ["system", "own"].map(|name| root.join(name));
        let listed = tar_gz(&[("firefox-146.0-1", FIREFOX_SYNC_DESC)]);
        for (folder, bytes, age) in [
            (&folders[0], listed.as_slice(), Duration::from_hours(24)),
            (
                &folders[1],
                b"<html>Sign in to the Wi-Fi</html>",
                Duration::ZERO,
            ),
        ] {
            fs::create_dir_all(folder).unwrap();
            let mut file = File::create(smoothie_pacman::db_file(folder, "extra")).unwrap();
            file.write_all(bytes).unwrap();
            file.set_modified(SystemTime::now() - age).unwrap();
        }
        let read = newest_readable(&folders, "extra");
        fs::remove_dir_all(&root).unwrap();
        assert!(read.unwrap().package("firefox").is_some());
    }

    #[test]
    fn something_that_is_not_a_tar_is_refused() {
        let not_tar = [b'x'; TAR_BLOCK_BYTES];
        assert!(matches!(
            SyncDb::from_archive("core", not_tar.as_slice()),
            Err(DamagedSyncDb::Archive(DamagedArchive::Header))
        ));
    }
}
