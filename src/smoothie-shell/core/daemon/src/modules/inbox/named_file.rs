use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::json;
use sha1::{Digest, Sha1};
use smoothie_fetch::http;

use super::Reader;
use super::commands::{arg, arg_key};
use super::look::text;
use super::saving::suggested_name;
use crate::mailbox::{Cmd, CmdError};
use crate::util::xdg;

const NAMED_FILES: &str = "smoothie/inbox/named";

fn linked_as(name: &str, file: &Path, within: &Path) -> io::Result<PathBuf> {
    let file_hash = http::hex(&Sha1::digest(file.as_os_str().as_encoded_bytes()));
    let folder = within.join(file_hash);
    fs::create_dir_all(&folder)?;
    let link = folder.join(name);
    match fs::remove_file(&link) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    fs::hard_link(file, &link)?;
    Ok(link)
}

impl Reader {
    pub(super) fn named_file(&self, cmd: Cmd) {
        let id = arg(&cmd, "message");
        let held = self
            .conversations
            .get(&arg_key(&cmd))
            .and_then(|c| c.model.held(&id))
            .filter(|message| !text(message, "media").is_empty());
        let Some(message) = held else {
            let refusal = format!("no downloaded file of message {id} on screen");
            return cmd.reply.err(CmdError::not_found(refusal));
        };
        let file = PathBuf::from(text(message, "media"));
        let name = suggested_name(message, &self.tz);
        match linked_as(&name, &file, &xdg::user_cache().join(NAMED_FILES)) {
            Ok(link) => cmd.reply.ok(json!({"path": link.to_string_lossy()})),
            Err(error) => {
                let refusal = format!("couldn't name {}: {error}", file.display());
                cmd.reply.err(CmdError::new("failed", refusal));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn a_file_gets_its_name_and_keeps_it_when_asked_again() {
        let scratch = Scratch::new("inbox-named-file");
        let file = scratch.0.join("3EB0.pdf");
        fs::write(&file, "invoice").unwrap();
        let first = linked_as("Invoice.pdf", &file, &scratch.0).unwrap();
        let again = linked_as("Invoice.pdf", &file, &scratch.0).unwrap();
        assert_eq!(first, again);
        assert_eq!(again.file_name().unwrap(), "Invoice.pdf");
        assert_eq!(fs::read_to_string(&again).unwrap(), "invoice");
    }

    #[test]
    fn two_files_of_one_name_stay_apart() {
        let scratch = Scratch::new("inbox-named-twins");
        let files = ["a.jpg", "b.jpg"].map(|name| scratch.0.join(name));
        for file in &files {
            fs::write(file, file.file_name().unwrap().as_encoded_bytes()).unwrap();
        }
        let links = files.map(|file| linked_as("Photo.jpg", &file, &scratch.0).unwrap());
        assert_eq!(fs::read_to_string(&links[0]).unwrap(), "a.jpg");
        assert_eq!(fs::read_to_string(&links[1]).unwrap(), "b.jpg");
    }
}
