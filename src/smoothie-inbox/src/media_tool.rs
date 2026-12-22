use std::ffi::OsStr;
use std::io::{Read as _, Write as _};
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

pub(crate) const PROBE_FOR: Duration = Duration::from_secs(10);
pub(crate) const THUMBNAIL_FOR: Duration = Duration::from_secs(10);
pub(crate) const CONVERT_FOR: Duration = Duration::from_mins(1);
const LOCAL_INPUT_ONLY: [&str; 2] = ["-protocol_whitelist", "file,pipe"];
const ONE_THREAD: [&str; 2] = ["-threads", "1"];
const ONE_FILTER_THREAD: [&str; 2] = ["-filter_threads", "1"];
const CHECK_EVERY: Duration = Duration::from_millis(20);

pub(crate) fn ffmpeg() -> Command {
    let mut command = Command::new("ffmpeg");
    command
        .arg("-hide_banner")
        .args(LOCAL_INPUT_ONLY)
        .args(ONE_FILTER_THREAD)
        .args(ONE_THREAD);
    command
}

pub(crate) fn output(command: &mut Command, target: impl AsRef<OsStr>) -> &mut Command {
    command.args(ONE_THREAD).arg(target)
}

pub(crate) fn ffprobe() -> Command {
    let mut command = Command::new("ffprobe");
    command.args(LOCAL_INPUT_ONLY);
    command
}

pub(crate) fn run(mut command: Command, input: Option<Vec<u8>>, limit: Duration) -> Option<Output> {
    command
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = command.spawn().ok()?;
    let feeder = child.stdin.take().zip(input).map(|(mut stdin, bytes)| {
        thread::spawn(move || {
            stdin.write_all(&bytes).ok();
        })
    });
    let reader = child.stdout.take().map(|mut stdout| {
        thread::spawn(move || {
            let mut out = Vec::new();
            stdout.read_to_end(&mut out).ok();
            out
        })
    });
    let deadline = Instant::now() + limit;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() < deadline => thread::sleep(CHECK_EVERY),
            _ => {
                child.kill().ok();
                child.wait().ok();
                break None;
            }
        }
    };
    if let Some(feeder) = feeder {
        feeder.join().ok();
    }
    let stdout = reader
        .and_then(|reader| reader.join().ok())
        .unwrap_or_default();
    Some(Output {
        status: status?,
        stdout,
        stderr: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use std::process::Command;
    use std::time::{Duration, Instant};

    #[test]
    fn a_run_past_its_limit_is_killed() {
        let mut command = Command::new("sleep");
        command.arg("5");
        let started = Instant::now();
        assert!(super::run(command, None, Duration::from_millis(100)).is_none());
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn input_goes_in_and_output_comes_back() {
        let got = super::run(
            Command::new("cat"),
            Some(b"hello".to_vec()),
            Duration::from_secs(5),
        )
        .expect("cat finished");
        assert!(got.status.success());
        assert_eq!(got.stdout, b"hello");
    }
}
