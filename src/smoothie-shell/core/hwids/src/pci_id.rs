use std::fmt;
use std::str::FromStr;

use thiserror::Error;

use crate::hex;

const NAME_GAP: &str = "  ";
const COMMENT_START: char = '#';
const NESTED: char = '\t';

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct PciId {
    pub vendor: u16,
    pub device: u16,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Error)]
#[error("a PCI id is vvvv:dddd in hex")]
pub struct NotAPciId;

impl PciId {
    #[must_use]
    pub fn name_in(self, names: &str) -> Option<String> {
        let vendor = format!("{:04x}", self.vendor);
        let device = format!("{:04x}", self.device);
        let mut in_vendor = false;
        for line in names
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with(COMMENT_START))
        {
            if !line.starts_with(NESTED) {
                in_vendor = line.starts_with(&vendor);
                continue;
            }
            let Some(entry) = line.strip_prefix(NESTED).filter(|_| in_vendor) else {
                continue;
            };
            if let Some(name) = entry
                .strip_prefix(&device)
                .and_then(|rest| rest.strip_prefix(NAME_GAP))
            {
                return Some(name.trim().to_owned());
            }
        }
        None
    }
}

impl FromStr for PciId {
    type Err = NotAPciId;

    fn from_str(text: &str) -> Result<PciId, NotAPciId> {
        let (vendor, device) = hex::vendor_product(text).ok_or(NotAPciId)?;
        Ok(PciId { vendor, device })
    }
}

impl fmt::Display for PciId {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            out,
            "{:04x}{}{:04x}",
            self.vendor,
            hex::VENDOR_PRODUCT_GAP,
            self.device
        )
    }
}
