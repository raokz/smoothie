use std::fmt;
use std::str::FromStr;

use thiserror::Error;

use crate::hex;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct UsbId {
    pub vendor: u16,
    pub product: u16,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Error)]
#[error("a USB id is vvvv:pppp in hex")]
pub struct NotAUsbId;

impl FromStr for UsbId {
    type Err = NotAUsbId;

    fn from_str(text: &str) -> Result<UsbId, NotAUsbId> {
        let (vendor, product) = hex::vendor_product(text).ok_or(NotAUsbId)?;
        Ok(UsbId { vendor, product })
    }
}

impl fmt::Display for UsbId {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            out,
            "{:04x}{}{:04x}",
            self.vendor,
            hex::VENDOR_PRODUCT_GAP,
            self.product
        )
    }
}
