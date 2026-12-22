use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};

pub const LONGEST_NAME_BYTES: usize = 255;

const WHOLE_SUFFIXES: &[&str] = &[".tar.gz", ".tar.xz", ".tar.zst", ".tar.bz2"];

#[must_use]
pub fn cut_to_fit(name: &[u8], room: usize) -> &[u8] {
    let cut = std::str::from_utf8(name)
        .map_or(name.len().min(room), |text| text.floor_char_boundary(room));
    &name[..cut]
}

#[must_use]
pub fn numbered(name: &OsStr, number: u32) -> OsString {
    let bytes = name.as_bytes();
    let number = format!(" {number}");
    let (stem, suffix) = bytes.split_at(suffix_at(bytes, number.len()));
    let room = LONGEST_NAME_BYTES - number.len() - suffix.len();
    let mut numbered = cut_to_fit(stem, room).to_vec();
    numbered.extend_from_slice(number.as_bytes());
    numbered.extend_from_slice(suffix);
    OsString::from_vec(numbered)
}

fn suffix_at(name: &[u8], number_bytes: usize) -> usize {
    let lower = name.to_ascii_lowercase();
    WHOLE_SUFFIXES
        .iter()
        .find(|suffix| lower.ends_with(suffix.as_bytes()) && lower.len() > suffix.len())
        .map(|suffix| name.len() - suffix.len())
        .or_else(|| {
            name.iter()
                .rposition(|byte| *byte == b'.')
                .filter(|at| *at > 0)
        })
        .filter(|at| name.len() - at + number_bytes < LONGEST_NAME_BYTES)
        .unwrap_or(name.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str, number: u32) -> String {
        numbered(OsStr::new(name), number)
            .to_string_lossy()
            .into_owned()
    }

    #[test]
    fn numbers_go_before_the_extension_and_tar_suffixes_stay_whole() {
        assert_eq!(named("photo.jpg", 2), "photo 2.jpg");
        assert_eq!(named("backup.tar.gz", 2), "backup 2.tar.gz");
        assert_eq!(named("Notes", 3), "Notes 3");
        assert_eq!(named(".bashrc", 2), ".bashrc 2");
        assert_eq!(named("a.b.c", 2), "a.b 2.c");
    }

    #[test]
    fn numbered_long_names_still_fit_a_name() {
        let wide = named(&"日".repeat(85), 2);
        assert!(wide.len() <= LONGEST_NAME_BYTES);
        assert!(wide.ends_with(" 2"), "{wide}");
        assert!(!wide.contains('\u{FFFD}'), "{wide}");

        let latin = named(&format!("{}.txt", "x".repeat(251)), 2);
        assert_eq!(latin.len(), LONGEST_NAME_BYTES);
        assert!(latin.ends_with("x 2.txt"), "{latin}");

        let all_extension = named(&format!("a.{}", "x".repeat(253)), 12);
        assert_eq!(all_extension.len(), LONGEST_NAME_BYTES);
        assert!(all_extension.ends_with(" 12"), "{all_extension}");
    }
}
