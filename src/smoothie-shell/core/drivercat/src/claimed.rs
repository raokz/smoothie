use std::collections::HashMap;
use std::collections::HashSet;

use crate::catalog::DriverCatalogError;
use crate::device::Device;
use crate::driver::Driver;

#[derive(Default)]
pub(crate) struct Claimed {
    ids: HashSet<String>,
    owners: HashMap<Device, String>,
}

impl Claimed {
    pub(crate) fn claim(&mut self, driver: Driver) -> Result<Driver, DriverCatalogError> {
        if self.ids.contains(&driver.id) {
            return Err(DriverCatalogError::SameId(driver.id));
        }
        let mut own = HashSet::new();
        for device in &driver.devices {
            let first = match self.owners.get(device) {
                Some(owner) => Some(owner.as_str()),
                None => (!own.insert(device)).then_some(driver.id.as_str()),
            };
            if let Some(first) = first {
                return Err(DriverCatalogError::SameDevice {
                    device: device.clone(),
                    first: first.to_owned(),
                    second: driver.id.clone(),
                });
            }
        }
        self.ids.insert(driver.id.clone());
        for device in &driver.devices {
            self.owners.insert(device.clone(), driver.id.clone());
        }
        Ok(driver)
    }
}
