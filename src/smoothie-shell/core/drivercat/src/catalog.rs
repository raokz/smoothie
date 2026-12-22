use std::fmt;

use thiserror::Error;
use toml_edit::DocumentMut;
use toml_edit::Item;
use toml_edit::Table;
use toml_edit::TomlError;

use crate::claimed::Claimed;
use crate::device::Device;
use crate::driver::Driver;
use crate::driver::Kind;
use crate::entry::Entry;

const ENTRIES: &str = "driver";
const VERSION: &str = "version";
const SERIAL: &str = "serial";
const TOP_LEVEL: [&str; 3] = [VERSION, SERIAL, ENTRIES];
const FORMAT_VERSION: i64 = 1;
const VERSION_SHAPE: &str = "the format version, `version = 1`";
const SERIAL_SHAPE: &str = "a whole number, 0 or more, raised with every change";

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct DriverCatalog {
    pub serial: u64,
    pub drivers: Vec<Driver>,
}

#[derive(Debug)]
pub struct LenientCatalog {
    pub catalog: DriverCatalog,
    pub skipped: Vec<Skipped>,
}

#[derive(Debug)]
pub struct Skipped {
    pub position: usize,
    pub id: Option<String>,
    pub reason: DriverCatalogError,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Mode {
    Strict,
    Lenient,
}

#[derive(Debug, Error)]
pub enum DriverCatalogError {
    #[error("the drivers file is not TOML: {0}")]
    Toml(#[from] TomlError),
    #[error("the drivers file needs `{key}`, {shape}")]
    TopLevel {
        key: &'static str,
        shape: &'static str,
    },
    #[error("the drivers file is format version {0}, and this reader knows version 1")]
    WrongVersion(i64),
    #[error(
        "`{0}` is not `version`, `serial` or a [[driver]] entry, and the file holds only those"
    )]
    Stray(String),
    #[error("`driver` must be written as [[driver]] entries")]
    NotEntries,
    #[error("[[driver]] entry {position} needs `{field}`")]
    Missing {
        position: usize,
        field: &'static str,
    },
    #[error("[[driver]] entry {position} has `{key}`, which no driver has")]
    UnknownKey { position: usize, key: String },
    #[error("[[driver]] entry {position}: `{field}` must be {shape}")]
    Malformed {
        position: usize,
        field: &'static str,
        shape: &'static str,
    },
    #[error(
        "[[driver]] entry {position}: `{field} = \"{word}\"` is not a {field} the catalog knows"
    )]
    UnknownWord {
        position: usize,
        field: &'static str,
        word: String,
    },
    #[error(
        "[[driver]] entry {position}: a {kind} driver is checked by `stock = \"{wanted}\"`, not \
         `\"{stock}\"`"
    )]
    StockMismatch {
        position: usize,
        kind: Kind,
        stock: &'static str,
        wanted: &'static str,
    },
    #[error("[[driver]] entry {position}: `{field}` is only for `stock = \"module\"`")]
    OnlyForModule {
        position: usize,
        field: &'static str,
    },
    #[error(
        "[[driver]] entry {0}: `stock_from` is a version of the first of `replaces`, and it has \
         none"
    )]
    StockFromWithoutReplaces(usize),
    #[error("[[driver]] entry {0} names no device: it needs `usb`, `pci` or `acpi`")]
    NoDevice(usize),
    #[error("two [[driver]] entries are called `{0}`")]
    SameId(String),
    #[error("{device} is listed again in `{second}` (first in `{first}`)")]
    SameDevice {
        device: Device,
        first: String,
        second: String,
    },
}

impl DriverCatalog {
    pub fn strict(text: &str) -> Result<DriverCatalog, DriverCatalogError> {
        read(text, Mode::Strict).map(|read| read.catalog)
    }

    pub fn lenient(text: &str) -> Result<LenientCatalog, DriverCatalogError> {
        read(text, Mode::Lenient)
    }
}

impl fmt::Display for Skipped {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.id {
            Some(id) => write!(out, "skipping `{id}`: {}", self.reason),
            None => write!(
                out,
                "skipping [[driver]] entry {}: {}",
                self.position, self.reason
            ),
        }
    }
}

fn read(text: &str, mode: Mode) -> Result<LenientCatalog, DriverCatalogError> {
    let document: DocumentMut = text.parse()?;
    format_version(&document)?;
    let serial = serial(&document)?;
    if mode == Mode::Strict
        && let Some((stray, _)) = document.iter().find(|&(key, _)| !TOP_LEVEL.contains(&key))
    {
        return Err(DriverCatalogError::Stray(stray.to_owned()));
    }
    let tables: Vec<&Table> = match document.get(ENTRIES) {
        None => Vec::new(),
        Some(item) => item
            .as_array_of_tables()
            .ok_or(DriverCatalogError::NotEntries)?
            .iter()
            .collect(),
    };
    let mut claimed = Claimed::default();
    let mut drivers = Vec::new();
    let mut skipped = Vec::new();
    for (position, table) in tables.into_iter().enumerate() {
        let entry = Entry {
            table,
            position,
            mode,
        };
        match entry.driver().and_then(|driver| claimed.claim(driver)) {
            Ok(driver) => drivers.push(driver),
            Err(reason) if mode == Mode::Lenient => skipped.push(Skipped {
                position,
                id: entry.written_id(),
                reason,
            }),
            Err(reason) => return Err(reason),
        }
    }
    Ok(LenientCatalog {
        catalog: DriverCatalog { serial, drivers },
        skipped,
    })
}

fn format_version(document: &DocumentMut) -> Result<(), DriverCatalogError> {
    let version =
        document
            .get(VERSION)
            .and_then(Item::as_integer)
            .ok_or(DriverCatalogError::TopLevel {
                key: VERSION,
                shape: VERSION_SHAPE,
            })?;
    if version == FORMAT_VERSION {
        Ok(())
    } else {
        Err(DriverCatalogError::WrongVersion(version))
    }
}

fn serial(document: &DocumentMut) -> Result<u64, DriverCatalogError> {
    document
        .get(SERIAL)
        .and_then(Item::as_integer)
        .and_then(|serial| u64::try_from(serial).ok())
        .ok_or(DriverCatalogError::TopLevel {
            key: SERIAL,
            shape: SERIAL_SHAPE,
        })
}
