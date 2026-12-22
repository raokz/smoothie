use std::env;
use std::os::unix::process::CommandExt;
use std::process::{Command, ExitCode};

const STOCK_PICKER: &str = "/usr/bin/hyprland-share-picker";
const CONFIG_HOME: &str = "XDG_CONFIG_HOME";

pub(crate) fn run() -> ExitCode {
    let _not_there = Command::new(STOCK_PICKER)
        .args(env::args_os().skip(1))
        .env_remove(CONFIG_HOME)
        .exec();
    ExitCode::FAILURE
}
