use std::fmt;
use std::str::FromStr;

use thiserror::Error;

use crate::device::Device;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    Fingerprint,
    Camera,
    Network,
    Bluetooth,
    Graphics,
    Sound,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Stock {
    Libfprint,
    Module { stock: String, offered: String },
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum StockRule {
    Libfprint,
    Module,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Error)]
#[error("not a word the driver catalog knows")]
pub struct UnknownWord;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Driver {
    pub id: String,
    pub kind: Kind,
    pub name: String,
    pub devices: Vec<Device>,
    pub packages: Vec<String>,
    pub replaces: Vec<String>,
    pub stock: Stock,
    pub stock_from: Option<String>,
    pub why: String,
    pub from: String,
}

impl Driver {
    #[must_use]
    pub fn stock_package(&self) -> Option<&str> {
        self.replaces.first().map(String::as_str)
    }
}

impl Kind {
    pub const ALL: [Kind; 6] = [
        Kind::Fingerprint,
        Kind::Camera,
        Kind::Network,
        Kind::Bluetooth,
        Kind::Graphics,
        Kind::Sound,
    ];

    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Kind::Fingerprint => "fingerprint",
            Kind::Camera => "camera",
            Kind::Network => "network",
            Kind::Bluetooth => "bluetooth",
            Kind::Graphics => "graphics",
            Kind::Sound => "sound",
        }
    }
}

impl Stock {
    #[must_use]
    pub fn key(&self) -> &'static str {
        match self {
            Stock::Libfprint => StockRule::Libfprint.key(),
            Stock::Module { .. } => StockRule::Module.key(),
        }
    }
}

impl StockRule {
    const ALL: [StockRule; 2] = [StockRule::Libfprint, StockRule::Module];

    pub(crate) fn of(kind: Kind) -> StockRule {
        match kind {
            Kind::Fingerprint => StockRule::Libfprint,
            Kind::Camera | Kind::Network | Kind::Bluetooth | Kind::Graphics | Kind::Sound => {
                StockRule::Module
            }
        }
    }

    pub(crate) fn key(self) -> &'static str {
        match self {
            StockRule::Libfprint => "libfprint",
            StockRule::Module => "module",
        }
    }
}

impl FromStr for Kind {
    type Err = UnknownWord;

    fn from_str(key: &str) -> Result<Kind, UnknownWord> {
        Kind::ALL
            .into_iter()
            .find(|kind| kind.key() == key)
            .ok_or(UnknownWord)
    }
}

impl FromStr for StockRule {
    type Err = UnknownWord;

    fn from_str(key: &str) -> Result<StockRule, UnknownWord> {
        StockRule::ALL
            .into_iter()
            .find(|rule| rule.key() == key)
            .ok_or(UnknownWord)
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(self.key())
    }
}

impl fmt::Display for Stock {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(self.key())
    }
}
