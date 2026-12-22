use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::path::PathBuf;

use thiserror::Error;

use crate::desc_archive;
use crate::desc_archive::DamagedArchive;

pub const SYNC_FOLDER: &str = "sync";
const DB_SUFFIX: &str = ".db";
const READ_BUFFER_BYTES: usize = 64 * 1024;
const NAME_FIELD: &str = "%NAME%";
const VERSION_FIELD: &str = "%VERSION%";

#[derive(Debug, Error)]
#[error("reading {}: {source}", path.display())]
pub struct SyncDbError {
    path: PathBuf,
    source: DamagedArchive,
}

impl SyncDbError {
    #[must_use]
    pub fn is_missing_file(&self) -> bool {
        self.source.is_missing_file()
    }
}

#[must_use]
pub fn db_file(sync_folder: &Path, repo: &str) -> PathBuf {
    sync_folder.join(format!("{repo}{DB_SUFFIX}"))
}

pub fn versions_in(
    db: &Path,
    wanted: &dyn Fn(&str) -> bool,
) -> Result<HashMap<String, String>, SyncDbError> {
    let failed = |source: DamagedArchive| SyncDbError {
        path: db.to_owned(),
        source,
    };
    let file = File::open(db).map_err(|error| failed(error.into()))?;
    let mut versions = HashMap::new();
    desc_archive::for_each_desc(
        BufReader::with_capacity(READ_BUFFER_BYTES, file),
        |desc| -> Result<(), DamagedArchive> {
            if let Some((name, version)) = name_and_version(desc)
                && wanted(name)
            {
                versions.insert(name.to_owned(), version.to_owned());
            }
            Ok(())
        },
    )
    .map_err(failed)?;
    Ok(versions)
}

fn name_and_version(desc: &str) -> Option<(&str, &str)> {
    let field = |header: &str| {
        let mut lines = desc.lines();
        lines.find(|line| *line == header)?;
        lines.next()
    };
    Some((field(NAME_FIELD)?, field(VERSION_FIELD)?))
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::fs;
    use std::io::Write;
    use std::process;

    use flate2::Compression as GzipLevel;
    use flate2::write::GzEncoder;
    use liblzma::write::XzEncoder;
    use ruzstd::encoding::CompressionLevel;

    use super::*;
    use crate::desc_archive::TAR_HEADER_BYTES;
    use crate::desc_archive::XZ_MAGIC;
    use crate::desc_archive::ZSTD_MAGIC;
    use crate::fixtures;

    const XZ_LEVEL: u32 = 1;

    fn written(case: &str, bytes: &[u8]) -> PathBuf {
        let folder = env::temp_dir().join(format!("smoothie-pacman-{}-{case}", process::id()));
        fs::create_dir_all(&folder).unwrap();
        let file = db_file(&folder, "extra");
        fs::write(&file, bytes).unwrap();
        file
    }

    fn read_back(case: &str, bytes: &[u8]) -> Result<HashMap<String, String>, SyncDbError> {
        let file = written(case, bytes);
        let versions = versions_in(&file, &|name: &str| name == "libfprint");
        fs::remove_dir_all(file.parent().unwrap()).unwrap();
        versions
    }

    fn libfprint_only() -> HashMap<String, String> {
        HashMap::from([("libfprint".to_string(), "1.96.0-1".to_string())])
    }

    fn two_packages() -> Vec<u8> {
        fixtures::sync_db(&[("libfprint", "1.96.0-1"), ("acl", "2.4.0-1")])
    }

    #[test]
    fn a_gzipped_db_gives_the_versions_of_the_wanted_names_only() {
        let mut gzip = GzEncoder::new(Vec::new(), GzipLevel::fast());
        gzip.write_all(&two_packages()).unwrap();
        let versions = read_back("gzip", &gzip.finish().unwrap()).unwrap();
        assert_eq!(versions, libfprint_only());
    }

    #[test]
    fn a_zstd_db_reads_as_the_same_tar() {
        let zstd =
            ruzstd::encoding::compress_to_vec(&two_packages()[..], CompressionLevel::Fastest);
        assert!(zstd.starts_with(ZSTD_MAGIC));
        assert_eq!(read_back("zstd", &zstd).unwrap(), libfprint_only());
    }

    #[test]
    fn an_xz_db_reads_as_the_same_tar() {
        let mut xz = XzEncoder::new(Vec::new(), XZ_LEVEL);
        xz.write_all(&two_packages()).unwrap();
        let xz = xz.finish().unwrap();
        assert!(xz.starts_with(XZ_MAGIC));
        assert_eq!(read_back("xz", &xz).unwrap(), libfprint_only());
    }

    #[test]
    fn a_plain_tar_reads_too_and_a_missing_db_says_so() {
        let file = written("plain", &fixtures::sync_db(&[("acl", "2.4.0-1")]));
        let versions = versions_in(&file, &|_: &str| true).unwrap();
        let missing = versions_in(&file.with_file_name("core.db"), &|_: &str| true);
        fs::remove_dir_all(file.parent().unwrap()).unwrap();
        assert_eq!(versions["acl"], "2.4.0-1");
        assert!(missing.unwrap_err().is_missing_file());
    }

    #[test]
    fn a_tar_that_ends_between_entries_keeps_what_it_read() {
        let mut cut = two_packages();
        cut.truncate(cut.len() - 2 * TAR_HEADER_BYTES);
        assert_eq!(read_back("clean-end", &cut).unwrap(), libfprint_only());
    }

    #[test]
    fn a_tar_cut_inside_a_header_is_an_error() {
        let mut cut = two_packages();
        cut.truncate(TAR_HEADER_BYTES / 2);
        assert!(!read_back("cut-header", &cut).unwrap_err().is_missing_file());
    }

    #[test]
    fn a_tar_cut_inside_an_entry_is_an_error() {
        let mut cut = two_packages();
        cut.truncate(2 * TAR_HEADER_BYTES + 10);
        assert!(!read_back("cut-entry", &cut).unwrap_err().is_missing_file());
    }

    #[test]
    fn a_file_that_is_not_an_archive_is_an_error() {
        let read = read_back("junk", &[b'x'; TAR_HEADER_BYTES]);
        assert!(!read.unwrap_err().is_missing_file());
    }
}
