use std::collections::VecDeque;

use jiff::Timestamp;
use serde_json::Value;
use serde_json::json;

pub(crate) use firmware::FIRMWARE_KIND;
use firmware::FirmwareSide;
use services::ServiceOutcome;

const MOST_WARNINGS: usize = 20;
const MOST_STEP_LINES: usize = 60;
const BUILD_PREFIX: &str = "build: ";
const WARNING_PREFIX: &str = "warning: ";
const PACNEW_SUFFIX: &str = ".pacnew";
const HOOK_FAILED: &str = "error: command failed to execute correctly";
const HOOK_RUNNING_SUFFIX: &str = "...";
const PKEXEC_REFUSED_EXITS: [i32; 2] = [126, 127];
const CANCELED: &str = "canceled";
const AUTH_REFUSED: &str = "auth_refused";
const PACMAN_FAILED: &str = "pacman_failed";
const UNCHANGED: &str = "Your system is unchanged.";
const HALF_DONE: &str = "Repair finishes the job.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    WaitingLock,
    WaitingOther,
    Auth,
    Plan,
    Download,
    Build,
    Install,
    Remove,
    Done,
    Failed,
    Canceled,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Step {
    n: u64,
    of: u64,
    package: String,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Failure {
    code: String,
    msg: String,
    unchanged: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum HelperLine {
    Started,
    Stage(Stage),
    BytesDone(u64),
    Step(Step),
    Changing,
    Log(String),
    Done {
        unchanged: bool,
        services: ServiceOutcome,
    },
    Failed(Failure),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Changes {
    Packages,
    Firmware,
}

struct Heading {
    kind: String,
    title: String,
    apps: Vec<String>,
    restart: bool,
    bytes_total: u64,
}

pub(crate) struct Progress {
    id: String,
    changes: Changes,
    kind: String,
    title: String,
    apps: Vec<String>,
    restart: bool,
    stage: Stage,
    helper_started: bool,
    step: Option<Step>,
    bytes_done: u64,
    bytes_total: u64,
    changing: bool,
    notes: LogNotes,
    step_lines: StepLines,
    error: Option<Failure>,
    services: ServiceOutcome,
    firmware: FirmwareSide,
    started: i64,
    end: Option<End>,
}

struct End {
    unchanged: bool,
    at: i64,
}

#[derive(Default)]
struct StepLines(VecDeque<String>);

#[derive(Default)]
struct LogNotes {
    hook_errors: Vec<String>,
    running_hook: Option<String>,
    pacnew: u64,
    warnings: Vec<String>,
}

impl Stage {
    fn name(self) -> &'static str {
        match self {
            Stage::WaitingLock => "waiting_lock",
            Stage::WaitingOther => "waiting_other",
            Stage::Auth => "auth",
            Stage::Plan => "plan",
            Stage::Download => "download",
            Stage::Build => "build",
            Stage::Install => "install",
            Stage::Remove => "remove",
            Stage::Done => "done",
            Stage::Failed => "failed",
            Stage::Canceled => "canceled",
        }
    }

    fn told_by_helper(name: &str) -> Option<Stage> {
        match name {
            "download" => Some(Stage::Download),
            "build" => Some(Stage::Build),
            "install" => Some(Stage::Install),
            "remove" => Some(Stage::Remove),
            _ => None,
        }
    }
}

impl Step {
    fn fraction(&self) -> f64 {
        self.n.saturating_sub(1) as f64 / self.of.max(1) as f64
    }

    fn to_json(&self) -> Value {
        json!({"n": self.n, "of": self.of, "package": self.package})
    }
}

impl Failure {
    fn ours(code: &str, reason: &str, unchanged: bool) -> Failure {
        let tail = if unchanged { UNCHANGED } else { HALF_DONE };
        Failure {
            code: code.to_string(),
            msg: format!("{reason} {tail}"),
            unchanged,
        }
    }

    #[must_use]
    pub(crate) fn not_set_up() -> Failure {
        Failure::ours(
            PACMAN_FAILED,
            "The Store isn't set up on this computer yet.",
            true,
        )
    }
}

impl HelperLine {
    #[must_use]
    pub(crate) fn parsed(line: &str) -> Option<HelperLine> {
        let said: Value = serde_json::from_str(line).ok()?;
        let (key, field) = said.as_object()?.iter().next()?;
        match key.as_str() {
            "started" => Some(HelperLine::Started),
            "stage" => Stage::told_by_helper(field.as_str()?).map(HelperLine::Stage),
            "bytes_done" => field.as_u64().map(HelperLine::BytesDone),
            "step" => Some(HelperLine::Step(Step {
                n: field.get("n")?.as_u64()?,
                of: field.get("of")?.as_u64()?,
                package: field.get("package")?.as_str()?.to_string(),
            })),
            "changing" => Some(HelperLine::Changing),
            "log" => field.as_str().map(|text| HelperLine::Log(text.to_string())),
            "done" => Some(HelperLine::Done {
                unchanged: is_true(field.get("unchanged")),
                services: ServiceOutcome::told_by_helper(field),
            }),
            "failed" => Some(HelperLine::Failed(Failure {
                code: field.get("code")?.as_str()?.to_string(),
                msg: field.get("msg")?.as_str()?.to_string(),
                unchanged: is_true(field.get("unchanged")),
            })),
            _ => None,
        }
    }
}

impl Progress {
    #[must_use]
    pub(crate) fn for_plan(id: String, plan: &Value) -> Progress {
        let text = |field: &str| {
            plan.get(field)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        let apps = plan
            .get("apps")
            .and_then(Value::as_array)
            .map(|apps| {
                apps.iter()
                    .filter_map(Value::as_str)
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default();
        let heading = Heading {
            kind: text("kind"),
            title: text("title"),
            apps,
            restart: is_true(plan.get("restart")),
            bytes_total: plan
                .get("download")
                .and_then(Value::as_u64)
                .unwrap_or_default(),
        };
        Progress::from_heading(id, heading, Changes::Packages, Stage::Auth)
    }

    fn from_heading(id: String, heading: Heading, changes: Changes, stage: Stage) -> Progress {
        let Heading {
            kind,
            title,
            apps,
            restart,
            bytes_total,
        } = heading;
        Progress {
            id,
            changes,
            kind,
            title,
            apps,
            restart,
            stage,
            helper_started: false,
            step: None,
            bytes_done: 0,
            bytes_total,
            changing: false,
            notes: LogNotes::default(),
            step_lines: StepLines::default(),
            error: None,
            services: ServiceOutcome::default(),
            firmware: FirmwareSide::default(),
            started: Timestamp::now().as_second(),
            end: None,
        }
    }

    #[must_use]
    pub(crate) fn changes(&self) -> Changes {
        self.changes
    }

    pub(crate) fn enter(&mut self, stage: Stage) {
        self.stage = stage;
    }

    pub(crate) fn heard(&mut self, line: HelperLine) {
        match line {
            HelperLine::Started => {
                self.helper_started = true;
                self.stage = Stage::Plan;
            }
            HelperLine::Stage(stage) => {
                self.stage = stage;
                self.step = None;
                self.step_lines = StepLines::default();
            }
            HelperLine::BytesDone(bytes) => self.bytes_done = bytes,
            HelperLine::Step(step) => self.step = Some(step),
            HelperLine::Changing => self.changing = true,
            HelperLine::Log(text) => {
                self.notes.heard(&text);
                self.step_lines.heard(text);
            }
            HelperLine::Done {
                unchanged,
                services,
            } => {
                self.services = services;
                self.ended(Stage::Done, unchanged, None);
            }
            HelperLine::Failed(failure) => {
                let stage = if failure.code == CANCELED {
                    Stage::Canceled
                } else {
                    Stage::Failed
                };
                self.ended(stage, failure.unchanged, Some(failure));
            }
        }
    }

    pub(crate) fn canceled_before_helper(&mut self) {
        let failure = Failure::ours(CANCELED, "Canceled.", true);
        self.ended(Stage::Canceled, true, Some(failure));
    }

    pub(crate) fn failed_before_helper(&mut self, failure: Failure) {
        self.ended(Stage::Failed, true, Some(failure));
    }

    pub(crate) fn helper_exited(&mut self, exit_code: Option<i32>) {
        if self.end.is_some() {
            return;
        }
        let refused = !self.helper_started
            && exit_code.is_some_and(|code| PKEXEC_REFUSED_EXITS.contains(&code));
        let (stage, failure) = if refused {
            (
                Stage::Canceled,
                Failure::ours(AUTH_REFUSED, "The password wasn't given.", true),
            )
        } else {
            (
                Stage::Failed,
                Failure::ours(PACMAN_FAILED, "Something went wrong.", !self.changing),
            )
        };
        let unchanged = failure.unchanged;
        self.ended(stage, unchanged, Some(failure));
    }

    pub(crate) fn ended_unexpectedly(&mut self) {
        match self.changes {
            Changes::Packages => self.helper_exited(None),
            Changes::Firmware => self.firmware_ended_unexpectedly(),
        }
    }

    #[must_use]
    pub(crate) fn changed_system(&self) -> bool {
        self.changing || self.end.as_ref().is_some_and(|end| !end.unchanged)
    }

    #[must_use]
    pub(crate) fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "kind": self.kind,
            "title": self.title,
            "apps": self.apps,
            "stage": self.stage.name(),
            "step": self.step.as_ref().map(Step::to_json),
            "fraction": self.fraction(),
            "bytes_done": self.bytes_done,
            "bytes_total": self.bytes_total,
            "cancellable": !self.changing && !self.firmware.cancel_closed && self.end.is_none(),
            "outcome": self.end.as_ref().map(|end| self.outcome(end)),
            "error": self.error.as_ref().map(|failure| {
                json!({"code": failure.code, "msg": failure.msg, "lines": self.step_lines.0})
            }),
            "started": self.started,
            "ended": self.end.as_ref().map(|end| end.at),
        })
    }

    fn ended(&mut self, stage: Stage, unchanged: bool, failure: Option<Failure>) {
        self.stage = stage;
        self.step = None;
        self.error = failure;
        self.end = Some(End {
            unchanged,
            at: Timestamp::now().as_second(),
        });
    }

    fn fraction(&self) -> Option<f64> {
        match self.stage {
            Stage::Download if self.bytes_total > 0 => {
                Some((self.bytes_done as f64 / self.bytes_total as f64).min(1.0))
            }
            Stage::Install if self.step.is_none() => self
                .firmware
                .percent
                .map(|percent| (f64::from(percent) / 100.0).min(1.0)),
            Stage::Build | Stage::Install | Stage::Remove => self.step.as_ref().map(Step::fraction),
            Stage::WaitingLock
            | Stage::WaitingOther
            | Stage::Auth
            | Stage::Plan
            | Stage::Download
            | Stage::Done
            | Stage::Failed
            | Stage::Canceled => None,
        }
    }

    fn outcome(&self, end: &End) -> Value {
        let finished = self.stage == Stage::Done && !end.unchanged;
        let restart_when = self.firmware.finish_restart.filter(|_| finished);
        let mut outcome = json!({
            "unchanged": end.unchanged,
            "restart": finished && (self.restart || restart_when.is_some()),
            "hook_errors": self.notes.hook_errors,
            "pacnew": self.notes.pacnew,
            "lines": self.notes.warnings,
            "started": self.services.started,
            "not_started": self.services.not_started,
            "joined": self.services.joined,
        });
        if let Some(when) = restart_when {
            outcome["restart_when"] = json!(when);
        }
        outcome
    }
}

impl StepLines {
    fn heard(&mut self, line: String) {
        if self.0.len() == MOST_STEP_LINES {
            self.0.pop_front();
        }
        let shown = match line.strip_prefix(BUILD_PREFIX) {
            Some(built) => built.to_string(),
            None => line,
        };
        self.0.push_back(shown);
    }
}

impl LogNotes {
    fn heard(&mut self, line: &str) {
        if line == HOOK_FAILED {
            let hook = self.running_hook.as_deref().unwrap_or(line).to_string();
            self.hook_errors.push(hook);
            return;
        }
        if let Some(hook) = running_hook(line) {
            self.running_hook = Some(hook.to_string());
            return;
        }
        let Some(warning) = line.strip_prefix(WARNING_PREFIX) else {
            return;
        };
        if warning.ends_with(PACNEW_SUFFIX) {
            self.pacnew += 1;
        }
        if self.warnings.len() < MOST_WARNINGS {
            self.warnings.push(warning.to_string());
        }
    }
}

fn running_hook(line: &str) -> Option<&str> {
    let counted = line.strip_prefix('(')?.strip_suffix(HOOK_RUNNING_SUFFIX)?;
    let (_, hook) = counted.split_once(") ")?;
    Some(hook)
}

fn is_true(field: Option<&Value>) -> bool {
    field.and_then(Value::as_bool).unwrap_or_default()
}

mod firmware;
mod services;
#[cfg(test)]
mod tests;
