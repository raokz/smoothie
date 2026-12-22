use std::fmt;
use std::str::FromStr;

use thiserror::Error;

const NUMBER_DIGITS: usize = 4;
const PNP_VENDOR_LETTERS: usize = 3;
const ACPI_VENDOR_CHARACTERS: usize = 4;

#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct AcpiHid(String);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Error)]
#[error("an ACPI hardware id is 3 letters or 4 letters and digits, then 4 hex digits")]
pub struct NotAnAcpiHid;

impl AcpiHid {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for AcpiHid {
    type Err = NotAnAcpiHid;

    fn from_str(text: &str) -> Result<AcpiHid, NotAnAcpiHid> {
        let hid = text.to_ascii_uppercase();
        if is_hid(&hid) {
            Ok(AcpiHid(hid))
        } else {
            Err(NotAnAcpiHid)
        }
    }
}

impl fmt::Display for AcpiHid {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

fn is_hid(hid: &str) -> bool {
    let Some(vendor_length) = hid.len().checked_sub(NUMBER_DIGITS) else {
        return false;
    };
    let (vendor, number) = hid.as_bytes().split_at(vendor_length);
    let vendor_fits = match vendor.len() {
        PNP_VENDOR_LETTERS => vendor.iter().all(u8::is_ascii_uppercase),
        ACPI_VENDOR_CHARACTERS => vendor
            .iter()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit()),
        _ => false,
    };
    vendor_fits
        && number
            .iter()
            .all(|byte| byte.is_ascii_digit() || (b'A'..=b'F').contains(byte))
}
