use miniz_oxide::deflate::CompressionLevel;
use miniz_oxide::deflate::compress_to_vec;

pub const LINK_PREFIX: &str = "https://raokz.github.io/smoothie/r#1.";
pub const LINK_BUDGET: usize = 600;

const DEFLATE_LEVEL: u8 = CompressionLevel::UberCompression as u8;
const BASE64URL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
const BYTES_PER_GROUP: usize = 3;
const BITS_PER_BYTE: usize = 8;
const BITS_PER_SYMBOL: usize = 6;
const SYMBOL_MASK: usize = 0b11_1111;

pub(super) fn link_to(summary: &str) -> String {
    let packed = compress_to_vec(summary.as_bytes(), DEFLATE_LEVEL);
    format!("{LINK_PREFIX}{}", base64url(&packed))
}

pub(super) fn fits(link: &str) -> bool {
    link.len() <= LINK_BUDGET
}

fn base64url(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().div_ceil(BYTES_PER_GROUP) * 4);
    for group in bytes.chunks(BYTES_PER_GROUP) {
        let bits = (0..BYTES_PER_GROUP).fold(0, |bits, index| {
            let byte = group.get(index).copied().unwrap_or(0);
            (bits << BITS_PER_BYTE) | usize::from(byte)
        });
        let symbols = (group.len() * BITS_PER_BYTE).div_ceil(BITS_PER_SYMBOL);
        let group_bits = BYTES_PER_GROUP * BITS_PER_BYTE;
        for symbol in 0..symbols {
            let shift = group_bits - BITS_PER_SYMBOL * (symbol + 1);
            text.push(char::from(BASE64URL[(bits >> shift) & SYMBOL_MASK]));
        }
    }
    text
}

#[cfg(test)]
pub(super) fn base64url_decoded(text: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut bits = 0;
    let mut held = 0;
    for symbol in text.bytes() {
        let value = BASE64URL
            .iter()
            .position(|known| *known == symbol)
            .expect("a base64url symbol");
        bits = (bits << BITS_PER_SYMBOL) | value;
        held += BITS_PER_SYMBOL;
        if held >= BITS_PER_BYTE {
            held -= BITS_PER_BYTE;
            bytes.push(u8::try_from((bits >> held) & 0xFF).expect("masked to a byte"));
            bits &= (1 << held) - 1;
        }
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64url_has_no_padding_and_the_url_safe_symbols() {
        assert_eq!(base64url(b""), "");
        assert_eq!(base64url(b"f"), "Zg");
        assert_eq!(base64url(b"fo"), "Zm8");
        assert_eq!(base64url(b"foo"), "Zm9v");
        assert_eq!(base64url(b"foob"), "Zm9vYg");
        assert_eq!(base64url(&[0xFB, 0xFF, 0xBF]), "-_-_");
    }

    #[test]
    fn decoding_gives_back_every_length() {
        let bytes: Vec<u8> = (0..=255).collect();
        for length in 0..bytes.len() {
            assert_eq!(
                base64url_decoded(&base64url(&bytes[..length])),
                &bytes[..length]
            );
        }
    }

    #[test]
    fn the_link_is_raw_deflate_behind_the_version_prefix() {
        let link = link_to("Smoothie install report");
        let packed = base64url_decoded(link.strip_prefix(LINK_PREFIX).unwrap());
        let unpacked = miniz_oxide::inflate::decompress_to_vec(&packed).unwrap();
        assert_eq!(unpacked, b"Smoothie install report");
    }

    const PAGE_TEXT: &str = "version: 2026-12-18 (engine 0.1.0)\nfailed: machine_packages tool_failed\n--- log\n14:06:57 Café ✓ <host>";
    const PAGE_LINK: &str = "https://raokz.github.io/smoothie/r#1.AWkAlv92ZXJzaW9uOiAyMDI2LTEyLTE4IChlbmdpbmUgMC4xLjApCmZhaWxlZDogbWFjaGluZV9wYWNrYWdlcyB0b29sX2ZhaWxlZAotLS0gbG9nCjE0OjA2OjU3IENhZsOpIOKckyA8aG9zdD4";

    #[test]
    fn the_link_is_the_one_the_report_page_is_tested_with() {
        assert_eq!(link_to(PAGE_TEXT), PAGE_LINK);
    }
}
