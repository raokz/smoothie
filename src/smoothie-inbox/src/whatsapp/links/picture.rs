use crate::media_tool::{self, THUMBNAIL_FOR, ffmpeg};

pub(super) fn jpeg(bytes: &[u8], across: u32) -> Option<Vec<u8>> {
    let mut convert = ffmpeg();
    convert
        .args(["-v", "error", "-i", "pipe:0", "-frames:v", "1", "-vf"])
        .arg(format!("scale='min({across},iw)':-2"))
        .args(["-f", "image2", "-c:v", "mjpeg", "-q:v", "5"]);
    media_tool::output(&mut convert, "pipe:1");
    let out = media_tool::run(convert, Some(bytes.to_vec()), THUMBNAIL_FOR)?;
    out.stdout.starts_with(b"\xFF\xD8").then_some(out.stdout)
}
pub(super) fn jpeg_size(jpeg: &[u8]) -> Option<(u32, u32)> {
    let mut i = 2;
    while i + 9 < jpeg.len() {
        if jpeg[i] != 0xFF {
            return None;
        }
        let marker = jpeg[i + 1];
        let length = usize::from(u16::from_be_bytes([jpeg[i + 2], jpeg[i + 3]]));
        if (0xC0..=0xC3).contains(&marker) {
            let h = u32::from(u16::from_be_bytes([jpeg[i + 5], jpeg[i + 6]]));
            let w = u32::from(u16::from_be_bytes([jpeg[i + 7], jpeg[i + 8]]));
            return Some((w, h));
        }
        i += 2 + length;
    }
    None
}
