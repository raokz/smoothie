use std::str::FromStr;

use toml_edit::Item;
use toml_edit::Table;

use crate::catalog::DriverCatalogError;
use crate::catalog::Mode;
use crate::device::Bus;
use crate::device::Device;
use crate::driver::Driver;
use crate::driver::Kind;
use crate::driver::Stock;
use crate::driver::StockRule;
use crate::shape;
use crate::shape::Shape;

const ID: &str = "id";
const KIND: &str = "kind";
const NAME: &str = "name";
const PACKAGES: &str = "packages";
const REPLACES: &str = "replaces";
const STOCK: &str = "stock";
const MODULE: &str = "module";
const OFFERED_MODULE: &str = "offered_module";
const STOCK_FROM: &str = "stock_from";
const WHY: &str = "why";
const FROM: &str = "from";
const FIELDS: [&str; 11] = [
    ID,
    KIND,
    NAME,
    PACKAGES,
    REPLACES,
    STOCK,
    MODULE,
    OFFERED_MODULE,
    STOCK_FROM,
    WHY,
    FROM,
];
const MODULE_FIELDS: [&str; 2] = [MODULE, OFFERED_MODULE];

pub(crate) struct Entry<'doc> {
    pub(crate) table: &'doc Table,
    pub(crate) position: usize,
    pub(crate) mode: Mode,
}

impl Entry<'_> {
    pub(crate) fn driver(&self) -> Result<Driver, DriverCatalogError> {
        if self.mode == Mode::Strict {
            self.known_keys_only()?;
        }
        let id = self.text(ID, &shape::LOWERCASE_ID)?;
        let kind: Kind = self.word(KIND)?;
        let rule: StockRule = self.word(STOCK)?;
        let wanted = StockRule::of(kind);
        if rule != wanted {
            return Err(DriverCatalogError::StockMismatch {
                position: self.position,
                kind,
                stock: rule.key(),
                wanted: wanted.key(),
            });
        }
        let replaces = self
            .list(REPLACES, &shape::PACKAGE_NAMES)?
            .unwrap_or_default();
        let stock_from = self.optional_text(STOCK_FROM, &shape::VERSION)?;
        if stock_from.is_some() && replaces.is_empty() {
            return Err(DriverCatalogError::StockFromWithoutReplaces(self.position));
        }
        Ok(Driver {
            id,
            kind,
            name: self.text(NAME, &shape::SHOWN_NAME)?,
            devices: self.devices()?,
            packages: self.packages()?,
            replaces,
            stock: self.stock(rule)?,
            stock_from,
            why: self.text(WHY, &shape::HTTPS_ADDRESS)?,
            from: self.text(FROM, &shape::LOWERCASE_ID)?,
        })
    }

    pub(crate) fn written_id(&self) -> Option<String> {
        self.table.get(ID).and_then(Item::as_str).map(str::to_owned)
    }

    fn known_keys_only(&self) -> Result<(), DriverCatalogError> {
        let is_known =
            |key: &str| FIELDS.contains(&key) || Bus::ALL.iter().any(|bus| bus.key() == key);
        match self.table.iter().find(|&(key, _)| !is_known(key)) {
            Some((key, _)) => Err(DriverCatalogError::UnknownKey {
                position: self.position,
                key: key.to_owned(),
            }),
            None => Ok(()),
        }
    }

    fn missing(&self, field: &'static str) -> DriverCatalogError {
        DriverCatalogError::Missing {
            position: self.position,
            field,
        }
    }

    fn malformed(&self, field: &'static str, shape: &'static str) -> DriverCatalogError {
        DriverCatalogError::Malformed {
            position: self.position,
            field,
            shape,
        }
    }

    fn optional_text(
        &self,
        field: &'static str,
        shape: &Shape,
    ) -> Result<Option<String>, DriverCatalogError> {
        self.table
            .get(field)
            .map(|item| {
                item.as_str()
                    .filter(|&text| (shape.fits)(text))
                    .map(str::to_owned)
                    .ok_or_else(|| self.malformed(field, shape.described))
            })
            .transpose()
    }

    fn text(&self, field: &'static str, shape: &Shape) -> Result<String, DriverCatalogError> {
        self.optional_text(field, shape)?
            .ok_or_else(|| self.missing(field))
    }

    fn word<T: FromStr>(&self, field: &'static str) -> Result<T, DriverCatalogError> {
        let item = self.table.get(field).ok_or_else(|| self.missing(field))?;
        let word = item
            .as_str()
            .ok_or_else(|| self.malformed(field, shape::WORD))?;
        word.parse().map_err(|_| DriverCatalogError::UnknownWord {
            position: self.position,
            field,
            word: word.to_owned(),
        })
    }

    fn list(
        &self,
        field: &'static str,
        shape: &Shape,
    ) -> Result<Option<Vec<String>>, DriverCatalogError> {
        let Some(item) = self.table.get(field) else {
            return Ok(None);
        };
        let texts: Option<Vec<String>> = item.as_array().and_then(|array| {
            array
                .iter()
                .map(|value| {
                    value
                        .as_str()
                        .filter(|&text| (shape.fits)(text))
                        .map(str::to_owned)
                })
                .collect()
        });
        texts
            .map(Some)
            .ok_or_else(|| self.malformed(field, shape.described))
    }

    fn devices(&self) -> Result<Vec<Device>, DriverCatalogError> {
        let mut devices = Vec::new();
        for bus in Bus::ALL {
            let Some(item) = self.table.get(bus.key()) else {
                continue;
            };
            let parsed: Option<Vec<Device>> = item.as_array().and_then(|array| {
                array
                    .iter()
                    .map(|value| {
                        value
                            .as_str()
                            .and_then(|text| Device::written_as_catalog_writes(bus, text))
                    })
                    .collect()
            });
            devices
                .extend(parsed.ok_or_else(|| self.malformed(bus.key(), shape::device_ids(bus)))?);
        }
        if devices.is_empty() {
            return Err(DriverCatalogError::NoDevice(self.position));
        }
        Ok(devices)
    }

    fn packages(&self) -> Result<Vec<String>, DriverCatalogError> {
        let packages = self
            .list(PACKAGES, &shape::PACKAGE_NAMES)?
            .ok_or_else(|| self.missing(PACKAGES))?;
        if packages.is_empty() {
            return Err(self.malformed(PACKAGES, shape::PACKAGE_NAMES.described));
        }
        Ok(packages)
    }

    fn stock(&self, rule: StockRule) -> Result<Stock, DriverCatalogError> {
        match rule {
            StockRule::Libfprint => match self.module_field_written() {
                Some(field) if self.mode == Mode::Strict => {
                    Err(DriverCatalogError::OnlyForModule {
                        position: self.position,
                        field,
                    })
                }
                Some(_) | None => Ok(Stock::Libfprint),
            },
            StockRule::Module => Ok(Stock::Module {
                stock: self.text(MODULE, &shape::MODULE_NAME)?,
                offered: self.text(OFFERED_MODULE, &shape::MODULE_NAME)?,
            }),
        }
    }

    fn module_field_written(&self) -> Option<&'static str> {
        MODULE_FIELDS
            .into_iter()
            .find(|&field| self.table.contains_key(field))
    }
}
