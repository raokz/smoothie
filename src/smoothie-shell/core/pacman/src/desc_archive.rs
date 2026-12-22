use std::io;
use std::io::BufRead;
use std::io::ErrorKind;
use std::io::Read;
use std::ops::Range;
use std::str;

use flate2::bufread::MultiGzDecoder;
use liblzma::bufread::XzDecoder;
use ruzstd::decoding::errors::FrameDecoderError;
use thiserror::Error;

use crate::zstd_frames::ZstdFrames;

const GZIP_MAGIC: &[u8] = &[0x1f, 0x8b];
pub(crate) const ZSTD_MAGIC: &[u8] = &[0x28, 0xb5, 0x2f, 0xfd];
pub(crate) const XZ_MAGIC: &[u8] = &[0xfd, b'7', b'z', b'X', b'Z', 0x00];
pub(crate) const TAR_HEADER_BYTES: usize = 512;
const TAR_BLOCK_BYTES: u64 = 512;
pub(crate) const TAR_NAME: Range<usize> = 0..100;
pub(crate) const TAR_SIZE: Range<usize> = 124..136;
pub(crate) const TAR_TYPE: usize = 156;
pub(crate) const TAR_MAGIC: Range<usize> = 257..262;
const USTAR_MAGIC: &[u8] = b"ustar";
const TAR_REGULAR_FILE: [u8; 2] = [b'0', 0];
pub(crate) const GNU_LONG_NAME: u8 = b'L';
pub(crate) const PAX_HEADER: u8 = b'x';
pub(crate) const PAX_PATH_KEY: &[u8] = b"path";
const PAX_LENGTH_END: u8 = b' ';
const PAX_KEY_END: u8 = b'=';
const PAX_RECORD_END: &[u8] = b"\n";
const OCTAL: u32 = 8;
const DESC_FILE: &[u8] = b"desc";

#[derive(Debug, Error)]
pub enum DamagedArchive {
    #[error(transparent)]
    Read(#[from] io::Error),
    #[error("the zstd stream: {0}")]
    Zstd(#[from] FrameDecoderError),
    #[error("a tar header is not valid (not a tar, gzip, zstd or xz archive?)")]
    Header,
    #[error("the archive holds no bytes at all")]
    Empty,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Compression {
    Gzip,
    Zstd,
    Xz,
    Plain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NextHeader {
    Read,
    End,
}

impl DamagedArchive {
    #[must_use]
    pub fn is_missing_file(&self) -> bool {
        let DamagedArchive::Read(error) = self else {
            return false;
        };
        error.kind() == ErrorKind::NotFound
    }
}

impl Compression {
    fn of(head: &[u8]) -> Compression {
        [
            (GZIP_MAGIC, Compression::Gzip),
            (ZSTD_MAGIC, Compression::Zstd),
            (XZ_MAGIC, Compression::Xz),
        ]
        .into_iter()
        .find(|(magic, _)| head.starts_with(magic))
        .map_or(Compression::Plain, |(_, compression)| compression)
    }
}

pub fn for_each_desc<E: From<DamagedArchive>>(
    mut archive: impl BufRead,
    each: impl FnMut(&str) -> Result<(), E>,
) -> Result<(), E> {
    let head = archive.fill_buf().map_err(DamagedArchive::from)?;
    match Compression::of(head) {
        Compression::Gzip => descs_in_tar(MultiGzDecoder::new(archive), each),
        Compression::Xz => descs_in_tar(XzDecoder::new_multi_decoder(archive), each),
        Compression::Zstd => {
            let tar = ZstdFrames::new(archive).map_err(DamagedArchive::from)?;
            descs_in_tar(tar, each)
        }
        Compression::Plain => descs_in_tar(archive, each),
    }
}

fn descs_in_tar<E: From<DamagedArchive>>(
    mut tar: impl Read,
    mut each: impl FnMut(&str) -> Result<(), E>,
) -> Result<(), E> {
    let mut header = [0; TAR_HEADER_BYTES];
    if next_header(&mut tar, &mut header)? == NextHeader::End {
        return Err(DamagedArchive::Empty.into());
    }
    let mut long_name: Option<Vec<u8>> = None;
    let mut data = Vec::new();
    loop {
        if header.iter().all(|&byte| byte == 0) {
            return Ok(());
        }
        if &header[TAR_MAGIC] != USTAR_MAGIC {
            return Err(DamagedArchive::Header.into());
        }
        let size = entry_size(&header)?;
        match header[TAR_TYPE] {
            GNU_LONG_NAME => {
                entry_read(&mut tar, size, &mut data)?;
                long_name = Some(until_nul(&data).to_vec());
            }
            PAX_HEADER => {
                entry_read(&mut tar, size, &mut data)?;
                if let Some(path) = pax_path(&data) {
                    long_name = Some(path.to_vec());
                }
            }
            type_flag => {
                let carried = long_name.take();
                let name = carried
                    .as_deref()
                    .unwrap_or_else(|| until_nul(&header[TAR_NAME]));
                if is_desc(type_flag, name) {
                    entry_read(&mut tar, size, &mut data)?;
                    each(&String::from_utf8_lossy(&data))?;
                } else {
                    bytes_skipped(&mut tar, size.next_multiple_of(TAR_BLOCK_BYTES))?;
                }
            }
        }
        if next_header(&mut tar, &mut header)? == NextHeader::End {
            return Ok(());
        }
    }
}

fn next_header(
    tar: &mut impl Read,
    header: &mut [u8; TAR_HEADER_BYTES],
) -> Result<NextHeader, DamagedArchive> {
    let mut filled = 0;
    while filled < header.len() {
        match tar.read(&mut header[filled..]) {
            Ok(0) if filled == 0 => return Ok(NextHeader::End),
            Ok(0) => return Err(io::Error::from(ErrorKind::UnexpectedEof).into()),
            Ok(read) => filled += read,
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(NextHeader::Read)
}

fn entry_read(tar: &mut impl Read, size: u64, data: &mut Vec<u8>) -> Result<(), DamagedArchive> {
    data.clear();
    let read = (&mut *tar).take(size).read_to_end(data)?;
    if (read as u64) < size {
        return Err(io::Error::from(ErrorKind::UnexpectedEof).into());
    }
    bytes_skipped(tar, size.next_multiple_of(TAR_BLOCK_BYTES) - size)
}

fn bytes_skipped(tar: &mut impl Read, length: u64) -> Result<(), DamagedArchive> {
    if io::copy(&mut (&mut *tar).take(length), &mut io::sink())? < length {
        return Err(io::Error::from(ErrorKind::UnexpectedEof).into());
    }
    Ok(())
}

fn entry_size(header: &[u8; TAR_HEADER_BYTES]) -> Result<u64, DamagedArchive> {
    let digits = header[TAR_SIZE]
        .split(|&byte| byte == 0 || byte == b' ')
        .find(|part| !part.is_empty())
        .ok_or(DamagedArchive::Header)?;
    let digits = str::from_utf8(digits).map_err(|_| DamagedArchive::Header)?;
    u64::from_str_radix(digits, OCTAL).map_err(|_| DamagedArchive::Header)
}

fn until_nul(field: &[u8]) -> &[u8] {
    let length = field
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(field.len());
    &field[..length]
}

fn pax_path(records: &[u8]) -> Option<&[u8]> {
    let mut rest = records;
    let mut path = None;
    while !rest.is_empty() {
        let length_end = rest.iter().position(|&byte| byte == PAX_LENGTH_END)?;
        let length: usize = str::from_utf8(&rest[..length_end]).ok()?.parse().ok()?;
        let record = rest
            .get(length_end + 1..length)?
            .strip_suffix(PAX_RECORD_END)?;
        rest = &rest[length..];
        let key_end = record.iter().position(|&byte| byte == PAX_KEY_END)?;
        if &record[..key_end] == PAX_PATH_KEY {
            path = Some(&record[key_end + 1..]);
        }
    }
    path
}

fn is_desc(type_flag: u8, name: &[u8]) -> bool {
    let file_name = name.rsplit(|&byte| byte == b'/').next().unwrap_or(name);
    TAR_REGULAR_FILE.contains(&type_flag) && file_name == DESC_FILE
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use liblzma::write::XzEncoder;
    use ruzstd::encoding::CompressionLevel;

    use super::*;
    use crate::fixtures;
    use crate::fixtures::LongName;

    const ACL_DESC: &str = "%NAME%\nacl\n\n%VERSION%\n2.4.0-1\n\n";
    const BASH_DESC: &str = "%NAME%\nbash\n\n%VERSION%\n5.3-1\n\n";
    const LONG_FOLDER_BYTES: usize = 120;
    const XZ_LEVEL: u32 = 1;

    fn descs(archive: &[u8]) -> Result<Vec<String>, DamagedArchive> {
        let mut read = Vec::new();
        for_each_desc(archive, |desc| -> Result<(), DamagedArchive> {
            read.push(desc.to_owned());
            Ok(())
        })?;
        Ok(read)
    }

    fn two_descs() -> Vec<u8> {
        fixtures::desc_tar(&[("acl-2.4.0-1", ACL_DESC), ("bash-5.3-1", BASH_DESC)])
    }

    fn long_path() -> String {
        format!("{}/desc", "a".repeat(LONG_FOLDER_BYTES))
    }

    #[test]
    fn a_desc_named_by_a_long_name_entry_is_read() {
        let tar = fixtures::long_named_desc_tar(&long_path(), ACL_DESC, LongName::Gnu);
        assert_eq!(descs(&tar).unwrap(), [ACL_DESC]);
    }

    #[test]
    fn a_desc_named_by_a_pax_path_is_read() {
        let tar = fixtures::long_named_desc_tar(&long_path(), ACL_DESC, LongName::Pax);
        assert_eq!(descs(&tar).unwrap(), [ACL_DESC]);
    }

    #[test]
    fn every_zstd_frame_is_read() {
        let tar = two_descs();
        let (first, second) = tar.split_at(tar.len() / 2);
        let mut zstd = ruzstd::encoding::compress_to_vec(first, CompressionLevel::Fastest);
        zstd.extend(ruzstd::encoding::compress_to_vec(
            second,
            CompressionLevel::Fastest,
        ));
        assert_eq!(descs(&zstd).unwrap(), [ACL_DESC, BASH_DESC]);
    }

    #[test]
    fn every_xz_stream_is_read() {
        let tar = two_descs();
        let mut xz = Vec::new();
        for half in [&tar[..tar.len() / 2], &tar[tar.len() / 2..]] {
            let mut stream = XzEncoder::new(Vec::new(), XZ_LEVEL);
            stream.write_all(half).unwrap();
            xz.extend(stream.finish().unwrap());
        }
        assert_eq!(descs(&xz).unwrap(), [ACL_DESC, BASH_DESC]);
    }

    #[test]
    fn no_bytes_at_all_is_a_damaged_archive() {
        assert!(matches!(descs(&[]), Err(DamagedArchive::Empty)));
        let zstd = ruzstd::encoding::compress_to_vec(io::empty(), CompressionLevel::Fastest);
        assert!(matches!(descs(&zstd), Err(DamagedArchive::Empty)));
    }
}
