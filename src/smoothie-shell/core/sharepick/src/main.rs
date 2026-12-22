mod asking;
mod fallback;
mod offer;
mod selection;

use std::io::{self, Write};
use std::process::ExitCode;

use crate::asking::Picked;
use crate::offer::Offer;

fn main() -> ExitCode {
    let offer = Offer::from_environment();
    match asking::picked(&offer) {
        Picked::Chosen(line) => print(&line),
        Picked::Dismissed => ExitCode::FAILURE,
        Picked::Unavailable => fallback::run(),
    }
}

fn print(line: &str) -> ExitCode {
    let mut out = io::stdout().lock();
    match out.write_all(line.as_bytes()).and_then(|()| out.flush()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}
