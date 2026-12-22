use std::env;
use std::path::Path;
use std::path::PathBuf;

use anyhow::Context;

pub(crate) struct Workspace {
    pub(crate) source: PathBuf,
    pub(crate) cache: PathBuf,
    pub(crate) out: PathBuf,
    pub(crate) sockets: PathBuf,
    installd: Option<PathBuf>,
    iso: Option<PathBuf>,
}

impl Workspace {
    pub(crate) fn from_environment() -> anyhow::Result<Self> {
        Ok(Self {
            source: required("SMOOTHIE_VMTEST_DIR")?,
            cache: required("SMOOTHIE_VMTEST_CACHE")?,
            out: required("SMOOTHIE_VMTEST_OUT")?,
            sockets: required("SMOOTHIE_VMTEST_SOCKETS")?,
            installd: optional("SMOOTHIE_VMTEST_INSTALLD"),
            iso: optional("SMOOTHIE_VMTEST_ISO"),
        })
    }

    pub(crate) fn iso(&self) -> anyhow::Result<&Path> {
        self.iso.as_deref().context(
            "no ISO to test: SMOOTHIE_VMTEST_ISO is empty and the builder's out folder has none",
        )
    }

    pub(crate) fn installd(&self) -> anyhow::Result<&Path> {
        self.installd
            .as_deref()
            .context("no test engine: SMOOTHIE_VMTEST_INSTALLD is empty (vmtest/run builds it)")
    }
}

fn optional(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn required(name: &str) -> anyhow::Result<PathBuf> {
    env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .with_context(|| format!("{name} is not set (vmtest/run sets it)"))
}
