#![expect(
    clippy::unwrap_used,
    reason = "a test stops at the first value it didn't expect, at the line that met it"
)]

pub mod common;

use std::path::PathBuf;

use common::Core;
use serde_json::json;
use smoothie_core_proto::Role;

fn tiny_screen(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "smoothie-core-lens-{}-{name}.ppm",
        std::process::id()
    ));
    let mut ppm = b"P6\n2 2\n255\n".to_vec();
    ppm.extend([0_u8; 12]);
    std::fs::write(&path, ppm).unwrap();
    path
}

#[test]
fn only_the_shell_opens_lens_so_no_other_client_gets_the_screen() {
    let screen = tiny_screen("open");
    let core = Core::start_with(
        &["--modules", "lens"],
        &[("SMOOTHIE_CORE_LENS_PICTURE", screen.to_str().unwrap())],
    );
    let mut other = core.client(Role::Ctl);
    let refused = other.call("lens.open", json!({})).unwrap().unwrap_err();
    assert_eq!(refused.code, "denied", "{refused:?}");
    let mut shell = core.client(Role::Ui);
    let shot = shell.call("lens.open", json!({})).unwrap().unwrap();
    assert_eq!(
        (shot["width"].as_f64(), shot["height"].as_f64()),
        (Some(2.0), Some(2.0))
    );
    shell.call("lens.close", json!({})).unwrap().unwrap();
    std::fs::remove_file(&screen).unwrap();
}
