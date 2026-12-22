use std::fs;
use std::path::Path;

use anyhow::Context;
use smoothie_driver_catalog::DriverCatalog;
use smoothie_driver_catalog::PUBLISHED_NAME;
use toml_edit::DocumentMut;

const SERIAL: &str = "serial";

pub(crate) fn published(source: &Path, out: &Path, previous: Option<&Path>) -> anyhow::Result<()> {
    let text =
        fs::read_to_string(source).with_context(|| format!("reading {}", source.display()))?;
    let catalog =
        DriverCatalog::strict(&text).with_context(|| format!("checking {}", source.display()))?;
    if let Some(previous) = previous {
        serial_raised(&text, catalog.serial, previous)?;
    }
    log::info!(
        "{} drivers, serial {}",
        catalog.drivers.len(),
        catalog.serial
    );
    fs::create_dir_all(out).with_context(|| format!("creating {}", out.display()))?;
    let published = out.join(PUBLISHED_NAME);
    fs::write(&published, text).with_context(|| format!("writing {}", published.display()))
}

fn serial_raised(text: &str, serial: u64, previous: &Path) -> anyhow::Result<()> {
    let before =
        fs::read_to_string(previous).with_context(|| format!("reading {}", previous.display()))?;
    if before == text {
        return Ok(());
    }
    let document: DocumentMut = before
        .parse()
        .with_context(|| format!("reading {} as TOML", previous.display()))?;
    if !document.contains_key(SERIAL) {
        log::warn!(
            "{} has no `serial`, so any serial follows it",
            previous.display()
        );
        return Ok(());
    }
    let last = DriverCatalog::lenient(&before)
        .with_context(|| format!("checking {}", previous.display()))?
        .catalog
        .serial;
    anyhow::ensure!(
        serial > last,
        "drivers.toml changed but its serial {serial} is not above the published {last}: raise \
         `serial`"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::path::PathBuf;
    use std::process;

    use super::*;

    const ENTRY: &str = r#"
[[driver]]
id = "reader"
kind = "fingerprint"
name = "Reader"
usb = ["1c7a:05a5"]
packages = ["reader"]
stock = "libfprint"
why = "https://example.com/reader"
from = "smoothie"
"#;

    fn folder(test: &str) -> PathBuf {
        let folder = env::temp_dir().join(format!(
            "smoothie-storebuild-drivers-{}-{test}",
            process::id()
        ));
        fs::remove_dir_all(&folder).ok();
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn catalog(serial: u64, name: &str) -> String {
        format!(
            "version = 1\nserial = {serial}\n{}",
            ENTRY.replace("\"Reader\"", &format!("\"{name}\""))
        )
    }

    fn published_over(test: &str, before: &str, now: &str) -> anyhow::Result<()> {
        let folder = folder(test);
        let source = folder.join("drivers.toml");
        let previous = folder.join("previous.toml");
        fs::write(&source, now).unwrap();
        fs::write(&previous, before).unwrap();
        let result = published(&source, &folder.join("out"), Some(&previous));
        fs::remove_dir_all(&folder).ok();
        result
    }

    #[test]
    fn a_change_needs_a_higher_serial() {
        assert!(published_over("same", &catalog(1, "Reader"), &catalog(1, "Reader")).is_ok());
        assert!(published_over("raised", &catalog(1, "Reader"), &catalog(2, "Renamed")).is_ok());
        assert!(published_over("kept", &catalog(1, "Reader"), &catalog(1, "Renamed")).is_err());
        assert!(published_over("lowered", &catalog(3, "Reader"), &catalog(2, "Renamed")).is_err());
    }

    #[test]
    fn a_published_copy_without_a_serial_is_followed_by_any() {
        assert!(published_over("unserialled", ENTRY, &catalog(0, "Reader")).is_ok());
    }

    #[test]
    fn a_published_copy_that_does_not_read_fails_the_check() {
        let bad_serial = catalog(1, "Reader").replace("serial = 1", "serial = \"one\"");
        assert!(published_over("bad-serial", &bad_serial, &catalog(2, "Renamed")).is_err());
        let newer_format = catalog(5, "Reader").replace("version = 1", "version = 2");
        assert!(published_over("newer-format", &newer_format, &catalog(2, "Renamed")).is_err());
        assert!(published_over("not-toml", "serial = [", &catalog(2, "Renamed")).is_err());
    }
}
