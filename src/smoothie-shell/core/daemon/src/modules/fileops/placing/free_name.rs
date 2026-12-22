use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};

use crate::util::free_name::{LONGEST_NAME_BYTES, numbered};

const LONGEST_CHAR_BYTES: usize = 4;

#[must_use]
pub(in super::super) fn may_be_cut(marked: &OsStr) -> bool {
    marked.len() + LONGEST_CHAR_BYTES > LONGEST_NAME_BYTES
}

pub(in super::super) fn made_under_free_name<Made>(
    folder: &Path,
    wanted: &OsStr,
    make: impl Fn(&Path) -> io::Result<Made>,
) -> io::Result<(PathBuf, Made)> {
    let mut number = 1;
    loop {
        let path = if number == 1 {
            folder.join(wanted)
        } else {
            folder.join(numbered(wanted, number))
        };
        match make(&path) {
            Ok(made) => return Ok((path, made)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => number += 1,
            Err(error) => return Err(error),
        }
    }
}
