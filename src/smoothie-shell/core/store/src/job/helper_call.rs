use std::iter;

use serde_json::Value;
use thiserror::Error;

const TARGET: &str = "target";
const DEPENDENCY: &str = "dependency";
const BUILD_TOOL: &str = "build_tool";
const REPO_SOURCE: &str = "repo";
const AUR_SOURCE: &str = "aur";
const REPO_FLAG: &str = "--repo";
const TARGET_FLAG: &str = "--target";
const SYSTEM_FIRST_FLAG: &str = "--system-first";
const START_FLAG: &str = "--start";
const JOIN_FLAG: &str = "--join";
const ANYWAY_FLAG: &str = "--anyway";
const REPLACING_FLAG: &str = "--replacing";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Verb {
    Install,
    Remove,
    Update,
    InstallBuilt,
    InstallStarting,
    Replace,
    Repair,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct HelperCall {
    pub(crate) verb: Verb,
    pub(crate) arguments: Vec<String>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub(crate) enum CallError {
    #[error("a plan of kind {0:?} can't run")]
    UnknownKind(Option<String>),
    #[error("the plan names no package to change")]
    NoTarget,
    #[error("the plan's AUR build {0} has no base or commit")]
    UnreadableBuild(String),
    #[error("a plan that replaces installed packages can't also build from the AUR")]
    ReplaceWithBuilds,
    #[error("a plan that replaces installed packages can't also end holds")]
    ReplaceEndingHolds,
    #[error("a plan that starts services can't also replace installed packages")]
    ServicesWithReplace,
    #[error("a plan that starts services can't also end holds")]
    ServicesEndingHolds,
}

struct PlanRows<'plan> {
    packages: &'plan [Value],
    builds: Vec<String>,
    replaces: Vec<String>,
    start: Vec<String>,
    join: Vec<String>,
    behind: bool,
}

struct BuildGroup<'plan> {
    source: String,
    packages: Vec<&'plan str>,
}

impl Verb {
    #[must_use]
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Verb::Install => "install",
            Verb::Remove => "remove",
            Verb::Update => "update",
            Verb::InstallBuilt => "install-built",
            Verb::InstallStarting => "install-starting",
            Verb::Replace => "replace",
            Verb::Repair => "repair",
        }
    }

    #[must_use]
    pub(crate) fn waits_for_pacman(self) -> bool {
        match self {
            Verb::Install
            | Verb::Remove
            | Verb::Update
            | Verb::InstallBuilt
            | Verb::InstallStarting
            | Verb::Replace => true,
            Verb::Repair => false,
        }
    }
}

impl HelperCall {
    pub(crate) fn for_plan(plan: &Value) -> Result<HelperCall, CallError> {
        let rows = PlanRows::of(plan)?;
        let ends_holds = plan.get("ends_holds").and_then(Value::as_bool) == Some(true);
        match plan.get("kind").and_then(Value::as_str) {
            Some("install") if ends_holds && !rows.replaces.is_empty() => {
                Err(CallError::ReplaceEndingHolds)
            }
            Some("install") if ends_holds && rows.has_services() => {
                Err(CallError::ServicesEndingHolds)
            }
            Some("install") if ends_holds => rows.install_anyway(),
            Some("install") => rows.install(),
            Some("remove") => Ok(HelperCall {
                verb: Verb::Remove,
                arguments: rows.targets()?,
            }),
            Some("update_all") => Ok(HelperCall {
                verb: Verb::Update,
                arguments: Vec::new(),
            }),
            Some("repair") => Ok(HelperCall {
                verb: Verb::Repair,
                arguments: Vec::new(),
            }),
            other => Err(CallError::UnknownKind(other.map(String::from))),
        }
    }

    #[must_use]
    pub(crate) fn argv(&self) -> Vec<&str> {
        iter::once(self.verb.as_str())
            .chain(self.arguments.iter().map(String::as_str))
            .collect()
    }
}

impl<'plan> PlanRows<'plan> {
    fn of(plan: &'plan Value) -> Result<PlanRows<'plan>, CallError> {
        let listed = |field: &str| {
            plan.get(field)
                .and_then(Value::as_array)
                .map_or(&[][..], Vec::as_slice)
        };
        let names = |value: &Value, field: &str| -> Vec<String> {
            value
                .get(field)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect()
        };
        let services = plan.get("services").unwrap_or(&Value::Null);
        Ok(PlanRows {
            packages: listed("packages"),
            builds: built_arguments(listed("aur"))?,
            replaces: listed("replaces")
                .iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect(),
            start: names(services, "start"),
            join: names(services, "join"),
            behind: plan.get("system_first").is_some_and(Value::is_object),
        })
    }

    fn has_services(&self) -> bool {
        !self.start.is_empty() || !self.join.is_empty()
    }

    fn install(self) -> Result<HelperCall, CallError> {
        if !self.builds.is_empty() {
            if !self.replaces.is_empty() {
                return Err(CallError::ReplaceWithBuilds);
            }
            let repo = self.names_from(REPO_SOURCE, &[TARGET, DEPENDENCY, BUILD_TOOL]);
            return Ok(self.install_built(repo));
        }
        let mut targets = self.targets()?;
        if !self.replaces.is_empty() {
            if self.has_services() {
                return Err(CallError::ServicesWithReplace);
            }
            push_flagged(&mut targets, REPLACING_FLAG, self.replaces);
            if self.behind {
                targets.push(SYSTEM_FIRST_FLAG.to_string());
            }
            return Ok(HelperCall {
                verb: Verb::Replace,
                arguments: targets,
            });
        }
        if self.has_services() {
            return Ok(self.install_starting(targets));
        }
        let verb = if self.behind {
            Verb::Update
        } else {
            Verb::Install
        };
        Ok(HelperCall {
            verb,
            arguments: targets,
        })
    }

    fn install_starting(self, mut arguments: Vec<String>) -> HelperCall {
        push_flagged(&mut arguments, START_FLAG, self.start);
        push_flagged(&mut arguments, JOIN_FLAG, self.join);
        if self.behind {
            arguments.push(SYSTEM_FIRST_FLAG.to_string());
        }
        HelperCall {
            verb: Verb::InstallStarting,
            arguments,
        }
    }

    fn install_anyway(&self) -> Result<HelperCall, CallError> {
        let mut arguments = vec![ANYWAY_FLAG.to_string()];
        arguments.extend(self.targets()?);
        Ok(HelperCall {
            verb: Verb::Update,
            arguments,
        })
    }

    fn install_built(self, repo: Vec<String>) -> HelperCall {
        let mut targets = self.names_from(REPO_SOURCE, &[TARGET]);
        targets.extend(self.names_from(AUR_SOURCE, &[TARGET]));
        let mut arguments = self.builds;
        push_flagged(&mut arguments, REPO_FLAG, repo);
        push_flagged(&mut arguments, TARGET_FLAG, targets);
        push_flagged(&mut arguments, START_FLAG, self.start);
        push_flagged(&mut arguments, JOIN_FLAG, self.join);
        if self.behind {
            arguments.push(SYSTEM_FIRST_FLAG.to_string());
        }
        HelperCall {
            verb: Verb::InstallBuilt,
            arguments,
        }
    }

    fn targets(&self) -> Result<Vec<String>, CallError> {
        let targets = self.names_from(REPO_SOURCE, &[TARGET]);
        if targets.is_empty() {
            return Err(CallError::NoTarget);
        }
        Ok(targets)
    }

    fn names_from(&self, source: &str, reasons: &[&str]) -> Vec<String> {
        self.packages
            .iter()
            .filter(|row| row.get("source").and_then(Value::as_str) == Some(source))
            .filter(|row| {
                row.get("reason")
                    .and_then(Value::as_str)
                    .is_some_and(|reason| reasons.contains(&reason))
            })
            .filter_map(|row| row.get("name").and_then(Value::as_str))
            .map(String::from)
            .collect()
    }
}

fn push_flagged(arguments: &mut Vec<String>, flag: &str, names: Vec<String>) {
    if names.is_empty() {
        return;
    }
    arguments.push(flag.to_string());
    arguments.extend(names);
}

fn built_arguments(aur: &[Value]) -> Result<Vec<String>, CallError> {
    let mut groups: Vec<BuildGroup<'_>> = Vec::new();
    for build in aur {
        let text = |field: &str| build.get(field).and_then(Value::as_str);
        let package = text("package").unwrap_or_default();
        let (Some(base), Some(commit)) = (text("base"), text("commit")) else {
            return Err(CallError::UnreadableBuild(package.to_string()));
        };
        let source = format!("{base}@{commit}");
        if let Some(group) = groups.last_mut().filter(|group| group.source == source) {
            group.packages.push(package);
            continue;
        }
        groups.push(BuildGroup {
            source,
            packages: vec![package],
        });
    }
    Ok(groups
        .into_iter()
        .map(|group| format!("{}/{}", group.source, group.packages.join(",")))
        .collect())
}

#[cfg(test)]
mod tests;
