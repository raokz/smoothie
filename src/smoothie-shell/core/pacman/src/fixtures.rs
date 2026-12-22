use crate::desc_archive::GNU_LONG_NAME;
use crate::desc_archive::PAX_HEADER;
use crate::desc_archive::PAX_PATH_KEY;
use crate::desc_archive::TAR_HEADER_BYTES;
use crate::desc_archive::TAR_MAGIC;
use crate::desc_archive::TAR_NAME;
use crate::desc_archive::TAR_SIZE;
use crate::desc_archive::TAR_TYPE;

const USTAR_MAGIC_AND_VERSION: &[u8] = b"ustar\x0000";
const FOLDER_TYPE: u8 = b'5';
const FILE_TYPE: u8 = b'0';
const END_BLOCKS: usize = 2;
const GNU_LONG_NAME_ENTRY: &str = "././@LongLink";
const PAX_HEADER_ENTRY: &str = "PaxHeader";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LongName {
    Gnu,
    Pax,
}

#[must_use]
pub fn tar_header(name: &str, size: usize, type_flag: u8) -> [u8; TAR_HEADER_BYTES] {
    let mut header = [0; TAR_HEADER_BYTES];
    header[..name.len()].copy_from_slice(name.as_bytes());
    let size_digits = TAR_SIZE.start..TAR_SIZE.end - 1;
    let width = size_digits.len();
    header[size_digits].copy_from_slice(format!("{size:0width$o}").as_bytes());
    header[TAR_TYPE] = type_flag;
    header[TAR_MAGIC.start..TAR_MAGIC.start + USTAR_MAGIC_AND_VERSION.len()]
        .copy_from_slice(USTAR_MAGIC_AND_VERSION);
    header
}

#[must_use]
pub fn sync_db(packages: &[(&str, &str)]) -> Vec<u8> {
    let entries: Vec<(String, String)> = packages
        .iter()
        .map(|(name, version)| {
            (
                format!("{name}-{version}"),
                format!("%NAME%\n{name}\n\n%VERSION%\n{version}\n\n"),
            )
        })
        .collect();
    let entries: Vec<(&str, &str)> = entries
        .iter()
        .map(|(folder, desc)| (folder.as_str(), desc.as_str()))
        .collect();
    desc_tar(&entries)
}

#[must_use]
pub fn desc_tar(descs: &[(&str, &str)]) -> Vec<u8> {
    let mut tar = Vec::new();
    for (folder, desc) in descs {
        pushed_entry(&mut tar, &format!("{folder}/"), FOLDER_TYPE, &[]);
        pushed_entry(
            &mut tar,
            &format!("{folder}/desc"),
            FILE_TYPE,
            desc.as_bytes(),
        );
    }
    ended(&mut tar);
    tar
}

#[must_use]
pub fn long_named_desc_tar(path: &str, desc: &str, long_name: LongName) -> Vec<u8> {
    let mut tar = Vec::new();
    match long_name {
        LongName::Gnu => pushed_entry(
            &mut tar,
            GNU_LONG_NAME_ENTRY,
            GNU_LONG_NAME,
            format!("{path}\0").as_bytes(),
        ),
        LongName::Pax => pushed_entry(
            &mut tar,
            PAX_HEADER_ENTRY,
            PAX_HEADER,
            &pax_record(PAX_PATH_KEY, path.as_bytes()),
        ),
    }
    let cut_name = &path[..path.len().min(TAR_NAME.len())];
    pushed_entry(&mut tar, cut_name, FILE_TYPE, desc.as_bytes());
    ended(&mut tar);
    tar
}

fn pax_record(key: &[u8], value: &[u8]) -> Vec<u8> {
    let body = [b" ".as_slice(), key, b"=", value, b"\n"].concat();
    let mut length = body.len();
    while length != length.to_string().len() + body.len() {
        length = length.to_string().len() + body.len();
    }
    [length.to_string().as_bytes(), body.as_slice()].concat()
}

fn pushed_entry(tar: &mut Vec<u8>, name: &str, type_flag: u8, data: &[u8]) {
    tar.extend_from_slice(&tar_header(name, data.len(), type_flag));
    tar.extend_from_slice(data);
    tar.resize(tar.len().next_multiple_of(TAR_HEADER_BYTES), 0);
}

fn ended(tar: &mut Vec<u8>) {
    tar.resize(tar.len() + END_BLOCKS * TAR_HEADER_BYTES, 0);
}
