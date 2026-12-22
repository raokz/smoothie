const HEX_DIGITS: usize = 4;
const HEX: u32 = 16;
pub(crate) const VENDOR_PRODUCT_GAP: char = ':';

pub(crate) fn vendor_product(text: &str) -> Option<(u16, u16)> {
    let (vendor, product) = text.split_once(VENDOR_PRODUCT_GAP)?;
    Some((four_hex(vendor)?, four_hex(product)?))
}

fn four_hex(text: &str) -> Option<u16> {
    if text.len() != HEX_DIGITS || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    u16::from_str_radix(text, HEX).ok()
}
