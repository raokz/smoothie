use std::fs;
use std::path::Path;
use std::path::PathBuf;

use anyhow::Context;

const INSTALLED_DIR: &str = "installed";
const SMBIOS_PREFIX: &str = "io.systemd.credential:";
const INSTALLED_CREDENTIALS: [(&str, &str); 6] = [
    (
        "systemd.extra-unit.smoothie-vmtest-check.service",
        "smoothie-vmtest-check.service",
    ),
    (
        "systemd.extra-unit.smoothie-vmtest-prompt.path",
        "smoothie-vmtest-prompt.path",
    ),
    (
        "systemd.extra-unit.smoothie-vmtest-prompt.service",
        "smoothie-vmtest-prompt.service",
    ),
    (
        "systemd.unit-dropin.sysinit.target~smoothie-vmtest",
        "sysinit.target.conf",
    ),
    (
        "systemd.unit-dropin.multi-user.target~smoothie-vmtest",
        "multi-user.target.conf",
    ),
    ("smoothie-vmtest.check", "check"),
];
const FIRMWARE_BOOT_CREDENTIALS: [(&str, &str); 6] = [
    (
        "systemd.extra-unit.smoothie-vmtest-front-end.service",
        "firmware-boot/smoothie-vmtest-front-end.service",
    ),
    (
        "systemd.extra-unit.smoothie-vmtest-install-log.service",
        "firmware-boot/smoothie-vmtest-install-log.service",
    ),
    (
        "systemd.extra-unit.smoothie-vmtest-screen.service",
        "firmware-boot/smoothie-vmtest-screen.service",
    ),
    ("smoothie-vmtest.screen", "firmware-boot/screen"),
    (
        "systemd.unit-dropin.multi-user.target~smoothie-vmtest",
        "firmware-boot/multi-user.target.conf",
    ),
    (
        "smoothie-vmtest.front-end",
        "guest/usr/lib/smoothie-vmtest/front-end",
    ),
];

pub(crate) fn installed_check_credentials(
    source: &Path,
    into: &Path,
) -> anyhow::Result<Vec<PathBuf>> {
    let files = source.join(INSTALLED_DIR);
    write_credentials(&INSTALLED_CREDENTIALS, &files, into)
}

pub(crate) fn firmware_boot_credentials(
    source: &Path,
    into: &Path,
) -> anyhow::Result<Vec<PathBuf>> {
    write_credentials(&FIRMWARE_BOOT_CREDENTIALS, source, into)
}

fn write_credentials(
    table: &[(&str, &str)],
    files: &Path,
    into: &Path,
) -> anyhow::Result<Vec<PathBuf>> {
    table
        .iter()
        .enumerate()
        .map(|(index, (name, file))| {
            let path = files.join(file);
            let content =
                fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
            let credential = into.join(format!("credential-{index}"));
            fs::write(&credential, format!("{SMBIOS_PREFIX}{name}={content}"))?;
            Ok(credential)
        })
        .collect()
}
