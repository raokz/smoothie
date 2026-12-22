mod aur;
mod cached_icons;
mod catalog_file;
mod check_exit;
mod drivers_file;
mod extension;
mod firmware;
mod image_queue;
mod images;
mod installed;
mod job;
mod live;
mod pacman;
mod pages;
mod part_of_smoothie;
mod plan;
mod restart_rule;
mod search;
mod serve;
mod update_notice;

use std::env;
use std::process::ExitCode;

use crate::check_exit::CheckExit;
use crate::drivers_file::Refreshed;
use crate::update_notice::UpdateNotice;

const SERVE: &str = "serve";
const CHECK: &str = "check";
const USAGE_EXIT: u8 = 2;

fn main() -> ExitCode {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    match env::args().nth(1).as_deref() {
        Some(SERVE) => served(),
        Some(CHECK) => checked(),
        _ => {
            log::error!("usage: smoothie-store serve | smoothie-store check");
            ExitCode::from(USAGE_EXIT)
        }
    }
}

fn served() -> ExitCode {
    match serve::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            log::error!("talking to smoothie-core: {error}");
            ExitCode::FAILURE
        }
    }
}

fn checked() -> ExitCode {
    let exits = [drivers_checked(), update_checked()];
    if exits.contains(&CheckExit::Failure) {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn drivers_checked() -> CheckExit {
    match drivers_file::refreshed_when_stale() {
        Ok(Refreshed::AlreadyFresh) => CheckExit::Success,
        Ok(Refreshed::Unchanged) => {
            log::info!("the driver catalog has not changed");
            CheckExit::Success
        }
        Ok(Refreshed::Downloaded) => {
            log::info!("the driver catalog is up to date");
            CheckExit::Success
        }
        Err(error) => {
            let exit = error.exit();
            log::log!(exit.level(), "the driver catalog is kept: {error}");
            exit
        }
    }
}

fn update_checked() -> CheckExit {
    match update_notice::checked() {
        Ok(UpdateNotice::NotDue) => CheckExit::Success,
        Ok(UpdateNotice::NothingWaiting) => {
            log::info!("no update is waiting");
            CheckExit::Success
        }
        Ok(UpdateNotice::Posted) => {
            log::info!("said that an update is waiting");
            CheckExit::Success
        }
        Err(error) => {
            let exit = error.exit();
            log::log!(
                exit.level(),
                "not said whether an update is waiting: {error}"
            );
            exit
        }
    }
}
