use std::path::PathBuf;

use crate::media_tool::{self, CONVERT_FOR, PROBE_FOR, THUMBNAIL_FOR, ffmpeg, ffprobe};

#[derive(Default)]
pub(super) struct Looked {
    pub width: u32,
    pub height: u32,
    pub seconds: u32,
    pub preview: Option<Vec<u8>>,
}

pub(super) fn look_at(path: &str) -> Looked {
    let mut looked = Looked::default();
    probe_shape(path, &mut looked);
    looked.preview = first_frame_preview(path);
    looked
}

fn probe_shape(path: &str, looked: &mut Looked) {
    let mut probe = ffprobe();
    probe
        .args(["-v", "error", "-select_streams", "v:0", "-show_entries"])
        .args([
            "stream=width,height:stream_side_data=rotation:format=duration",
            "-of",
            "default=nw=1",
        ])
        .arg(path);
    let Some(out) = media_tool::run(probe, None, PROBE_FOR) else {
        return;
    };
    let mut turned = false;
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        match line.split_once('=') {
            Some(("width", v)) => looked.width = v.parse().unwrap_or(0),
            Some(("height", v)) => looked.height = v.parse().unwrap_or(0),
            Some(("duration", v)) => looked.seconds = rounded_seconds(v),
            Some(("rotation", v)) => turned = matches!(v.trim_start_matches('-'), "90" | "270"),
            _ => {}
        }
    }
    if turned {
        (looked.width, looked.height) = (looked.height, looked.width);
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a probed duration is rounded, and a float cast to u32 saturates"
)]
fn rounded_seconds(text: &str) -> u32 {
    text.parse::<f64>().map_or(0, |s| s.round() as u32)
}

fn first_frame_preview(path: &str) -> Option<Vec<u8>> {
    let mut preview = ffmpeg();
    preview
        .args([
            "-v",
            "error",
            "-i",
            path,
            "-frames:v",
            "1",
            "-vf",
            "scale=100:-2",
            "-f",
            "image2",
            "-c:v",
            "mjpeg",
        ])
        .args(["-q:v", "6"]);
    media_tool::output(&mut preview, "pipe:1");
    media_tool::run(preview, None, THUMBNAIL_FOR)
        .map(|out| out.stdout)
        .filter(|jpeg| jpeg.starts_with(b"\xFF\xD8"))
}

pub(super) async fn make_poster(video: PathBuf, poster: PathBuf) {
    tokio::task::spawn_blocking(move || {
        if let Some(dir) = poster.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut make = ffmpeg();
        make.args(["-v", "error", "-y", "-i"]).arg(&video).args([
            "-frames:v",
            "1",
            "-vf",
            "scale='min(720,iw)':-2",
            "-q:v",
            "4",
        ]);
        let part = poster.with_extension("part.jpg");
        media_tool::output(&mut make, &part);
        let made = media_tool::run(make, None, CONVERT_FOR);
        if made.is_some_and(|made| made.status.success()) {
            std::fs::rename(&part, &poster)?;
        } else {
            std::fs::remove_file(&part).ok();
        }
        Ok::<(), std::io::Error>(())
    })
    .await
    .ok();
}
