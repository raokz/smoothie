use std::time::Duration;
use std::time::SystemTime;

use smoothie_install_proto::DiskEffect;
use smoothie_install_proto::ErrorCode;

use super::StepError;
use super::target::TargetFiles;
use super::tool;
use crate::runner::DATE;
use crate::runner::Runner;
use crate::runner::ToolCall;
use crate::runner::ToolOutput;

pub(crate) const CLOCK_EPOCH: &str = "/usr/lib/clock-epoch";
const QUICK: Duration = Duration::from_mins(1);
const CLOCK_WORDS: [&str; 4] = [
    "in the future",
    "time warp",
    "clock problem",
    "not yet valid",
];

pub(crate) async fn not_before_the_image<R: Runner>(
    runner: &R,
    files: &TargetFiles<'_>,
) -> Result<(), StepError> {
    let Some(status) = files.status(CLOCK_EPOCH).await? else {
        return Ok(());
    };
    let Ok(built) = u64::try_from(status.st_mtime) else {
        return Ok(());
    };
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    if now >= built {
        return Ok(());
    }
    let at = format!("--set=@{built}");
    let call = ToolCall::write(DATE, &["--utc", &at], QUICK);
    tool::succeeded(runner, &call, files.effect)
        .await
        .map_err(|error| error.with_code(ErrorCode::ClockWrong))?;
    Ok(())
}

pub(crate) async fn succeeded<R: Runner>(
    runner: &R,
    call: &ToolCall<'_>,
    effect: &DiskEffect,
) -> Result<ToolOutput, StepError> {
    let output = tool::finished(runner, call, effect).await?;
    if output.succeeded() {
        return Ok(output);
    }
    let error = StepError::tool_failed(call, &output, effect.clone());
    if blames_the_clock(&output.stderr) {
        Err(error.with_code(ErrorCode::ClockWrong))
    } else {
        Err(error)
    }
}

fn blames_the_clock(stderr: &[u8]) -> bool {
    let text = String::from_utf8_lossy(stderr);
    CLOCK_WORDS.iter().any(|words| text.contains(words))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_from_the_future_blames_the_clock_wherever_gpg_says_so() {
        let mut stderr = String::from(
            "gpg: key E3346CE20DC3A157 was created 32 days in the future (time warp or clock problem)\n",
        );
        stderr.extend((0..40).map(|key| format!("==> Locally signing key {key:040X}...\n")));
        stderr.push_str(
            "==> ERROR: F2EBE76BC4A2786263E22087E3346CE20DC3A157 could not be locally signed.\n",
        );
        assert!(blames_the_clock(stderr.as_bytes()));
    }

    #[test]
    fn any_other_failure_does_not_blame_the_clock() {
        assert!(!blames_the_clock(
            b"error: failed to commit transaction (conflicting files)\n"
        ));
    }
}
