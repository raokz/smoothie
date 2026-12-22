use serde_json::json;

use super::*;

const TOOL_COMMIT: &str = "1111111111111111111111111111111111111111";
const LIB_COMMIT: &str = "2222222222222222222222222222222222222222";

fn row(name: &str, source: &str, reason: &str) -> Value {
    json!({"name": name, "source": source, "reason": reason})
}

fn argv_of(plan: &Value) -> Vec<String> {
    let call = HelperCall::for_plan(plan).unwrap();
    call.argv().into_iter().map(String::from).collect()
}

fn aur_install(system_first: &Value) -> Value {
    json!({
        "kind": "install",
        "packages": [
            row("gtk4", "repo", "dependency"),
            row("cargo", "repo", "build_tool"),
            row("libtool-bin", "aur", "dependency"),
            row("tool", "aur", "target"),
            row("tool-cli", "aur", "dependency"),
        ],
        "aur": [
            {"package": "libtool-bin", "base": "libtool-bin", "commit": LIB_COMMIT},
            {"package": "tool", "base": "tool", "commit": TOOL_COMMIT},
            {"package": "tool-cli", "base": "tool", "commit": TOOL_COMMIT},
        ],
        "system_first": system_first,
    })
}

#[test]
fn a_repo_app_with_an_aur_companion_names_both_as_targets_of_one_built_install() {
    let plan = json!({
        "kind": "install",
        "packages": [
            row("steam", "repo", "target"),
            row("lib32-mesa", "repo", "dependency"),
            row("ge-proton", "aur", "target"),
        ],
        "aur": [{"package": "ge-proton", "base": "ge-proton", "commit": TOOL_COMMIT}],
        "system_first": null,
    });
    let built = format!("ge-proton@{TOOL_COMMIT}/ge-proton");
    assert_eq!(
        argv_of(&plan),
        [
            "install-built",
            built.as_str(),
            "--repo",
            "steam",
            "lib32-mesa",
            "--target",
            "steam",
            "ge-proton"
        ]
    );
}

#[test]
fn a_repo_install_installs_only_its_target() {
    let plan = json!({
        "kind": "install",
        "packages": [row("gimp", "repo", "target"), row("babl", "repo", "dependency")],
        "aur": [],
        "system_first": null,
    });
    assert_eq!(argv_of(&plan), ["install", "gimp"]);
}

#[test]
fn an_install_behind_the_mirrors_updates_the_system_with_it() {
    let plan = json!({
        "kind": "install",
        "packages": [row("gimp", "repo", "target"), row("glibc", "repo", "update")],
        "aur": [],
        "system_first": {"count": 1, "download": 10, "restart": true},
    });
    assert_eq!(argv_of(&plan), ["update", "gimp"]);
}

#[test]
fn an_install_that_replaces_names_them_under_replace_and_the_system_first_when_behind() {
    let plan = json!({
        "kind": "install",
        "packages": [
            row("libfprint-egismoc-sdcp", "repo", "target"),
            row("glibc", "repo", "update"),
        ],
        "replaces": ["libfprint"],
        "aur": [],
        "system_first": {"count": 1, "download": 10, "restart": false},
    });
    assert_eq!(
        argv_of(&plan),
        [
            "replace",
            "libfprint-egismoc-sdcp",
            "--replacing",
            "libfprint",
            "--system-first"
        ]
    );
    let mut current = plan;
    current["system_first"] = Value::Null;
    assert_eq!(
        argv_of(&current),
        [
            "replace",
            "libfprint-egismoc-sdcp",
            "--replacing",
            "libfprint"
        ]
    );
    let replacing_nothing = json!({
        "kind": "install",
        "packages": [row("libfprint", "repo", "target")],
        "replaces": [],
        "system_first": {"count": 0, "download": 0, "restart": false},
    });
    assert_eq!(argv_of(&replacing_nothing), ["update", "libfprint"]);
}

#[test]
fn a_replace_is_refused_beside_aur_builds_or_ended_holds_instead_of_dropped() {
    let mut built = aur_install(&Value::Null);
    built["replaces"] = json!(["libfprint"]);
    assert_eq!(
        HelperCall::for_plan(&built),
        Err(CallError::ReplaceWithBuilds)
    );
    let anyway = json!({
        "kind": "install",
        "ends_holds": true,
        "packages": [row("firefox", "repo", "target")],
        "replaces": ["libfprint"],
        "aur": [],
        "system_first": {"count": 0, "download": 0, "restart": false},
    });
    assert_eq!(
        HelperCall::for_plan(&anyway),
        Err(CallError::ReplaceEndingHolds)
    );
}

#[test]
fn install_anyway_updates_the_system_with_its_target_after_ending_the_hold() {
    let plan = json!({
        "kind": "install",
        "ends_holds": true,
        "packages": [row("firefox", "repo", "target"), row("glibc", "repo", "update")],
        "aur": [],
        "system_first": {"count": 1, "download": 10, "restart": true},
    });
    assert_eq!(argv_of(&plan), ["update", "--anyway", "firefox"]);
    let without_target = json!({"kind": "install", "ends_holds": true, "packages": []});
    assert_eq!(
        HelperCall::for_plan(&without_target),
        Err(CallError::NoTarget)
    );
}

#[test]
fn a_remove_names_its_target_and_leaves_dependencies_to_pacman() {
    let plan = json!({
        "kind": "remove",
        "packages": [row("gimp", "repo", "target"), row("babl", "repo", "dependency")],
    });
    assert_eq!(argv_of(&plan), ["remove", "gimp"]);
}

#[test]
fn update_all_and_repair_take_no_names() {
    let update_all = json!({"kind": "update_all", "packages": [row("glibc", "repo", "update")]});
    assert_eq!(argv_of(&update_all), ["update"]);
    assert_eq!(argv_of(&json!({"kind": "repair"})), ["repair"]);
}

#[test]
fn an_aur_install_builds_in_order_and_groups_split_packages_of_one_base() {
    let lib = format!("libtool-bin@{LIB_COMMIT}/libtool-bin");
    let tool = format!("tool@{TOOL_COMMIT}/tool,tool-cli");
    assert_eq!(
        argv_of(&aur_install(&Value::Null)),
        [
            "install-built",
            lib.as_str(),
            tool.as_str(),
            "--repo",
            "gtk4",
            "cargo",
            "--target",
            "tool"
        ]
    );
}

#[test]
fn an_aur_install_behind_the_mirrors_builds_under_install_built_with_the_system_first() {
    let behind = json!({"count": 3, "download": 0, "restart": false});
    let lib = format!("libtool-bin@{LIB_COMMIT}/libtool-bin");
    let tool = format!("tool@{TOOL_COMMIT}/tool,tool-cli");
    assert_eq!(
        argv_of(&aur_install(&behind)),
        [
            "install-built",
            lib.as_str(),
            tool.as_str(),
            "--repo",
            "gtk4",
            "cargo",
            "--target",
            "tool",
            "--system-first"
        ]
    );
}

#[test]
fn a_split_group_names_only_the_target_package_as_the_app() {
    let plan = json!({
        "kind": "install",
        "packages": [row("tool-cli", "aur", "dependency"), row("tool", "aur", "target")],
        "aur": [
            {"package": "tool-cli", "base": "tool", "commit": TOOL_COMMIT},
            {"package": "tool", "base": "tool", "commit": TOOL_COMMIT},
        ],
        "system_first": null,
    });
    let tool = format!("tool@{TOOL_COMMIT}/tool-cli,tool");
    assert_eq!(
        argv_of(&plan),
        ["install-built", tool.as_str(), "--target", "tool"]
    );
}

#[test]
fn a_plan_without_a_target_or_a_known_kind_is_refused() {
    let empty_install = json!({"kind": "install", "packages": []});
    assert_eq!(
        HelperCall::for_plan(&empty_install),
        Err(CallError::NoTarget)
    );
    assert_eq!(
        HelperCall::for_plan(&json!({"kind": "downgrade"})),
        Err(CallError::UnknownKind(Some("downgrade".to_string())))
    );
}

#[test]
fn an_aur_build_without_its_commit_is_refused() {
    let plan = json!({
        "kind": "install",
        "aur": [{"package": "tool", "base": "tool"}],
    });
    assert_eq!(
        HelperCall::for_plan(&plan),
        Err(CallError::UnreadableBuild("tool".to_string()))
    );
}

fn with_services(mut plan: Value) -> Value {
    plan["services"] = json!({"start": ["nordvpnd.service"], "join": ["nordvpn"]});
    plan
}

#[test]
fn a_repo_install_with_services_starts_them_under_install_starting() {
    let plan = with_services(json!({
        "kind": "install",
        "packages": [row("nordvpn", "repo", "target"), row("babl", "repo", "dependency")],
        "aur": [],
        "system_first": null,
    }));
    assert_eq!(
        argv_of(&plan),
        [
            "install-starting",
            "nordvpn",
            "--start",
            "nordvpnd.service",
            "--join",
            "nordvpn"
        ]
    );
    let mut behind = plan;
    behind["system_first"] = json!({"count": 1, "download": 0, "restart": false});
    behind["services"] = json!({"start": ["a.service", "b.service"], "join": []});
    assert_eq!(
        argv_of(&behind),
        [
            "install-starting",
            "nordvpn",
            "--start",
            "a.service",
            "b.service",
            "--system-first"
        ]
    );
    assert!(Verb::InstallStarting.waits_for_pacman());
}

#[test]
fn an_aur_install_with_services_names_them_after_its_targets() {
    let tool = format!("tool@{TOOL_COMMIT}/tool,tool-cli");
    let lib = format!("libtool-bin@{LIB_COMMIT}/libtool-bin");
    let behind = json!({"count": 3, "download": 0, "restart": false});
    assert_eq!(
        argv_of(&with_services(aur_install(&behind))),
        [
            "install-built",
            lib.as_str(),
            tool.as_str(),
            "--repo",
            "gtk4",
            "cargo",
            "--target",
            "tool",
            "--start",
            "nordvpnd.service",
            "--join",
            "nordvpn",
            "--system-first"
        ]
    );
}

#[test]
fn empty_services_leave_the_plain_verbs_alone() {
    let plan = json!({
        "kind": "install",
        "packages": [row("gimp", "repo", "target")],
        "services": {"start": [], "join": []},
        "system_first": null,
    });
    assert_eq!(argv_of(&plan), ["install", "gimp"]);
}

#[test]
fn services_are_refused_beside_a_replace_or_ended_holds_instead_of_dropped() {
    let replacing = with_services(json!({
        "kind": "install",
        "packages": [row("driver", "repo", "target")],
        "replaces": ["libfprint"],
    }));
    assert_eq!(
        HelperCall::for_plan(&replacing),
        Err(CallError::ServicesWithReplace)
    );
    let anyway = with_services(json!({
        "kind": "install",
        "ends_holds": true,
        "packages": [row("firefox", "repo", "target")],
    }));
    assert_eq!(
        HelperCall::for_plan(&anyway),
        Err(CallError::ServicesEndingHolds)
    );
}

#[test]
fn every_verb_waits_for_pacman_except_repair_which_clears_a_stale_lock() {
    assert!(Verb::Install.waits_for_pacman());
    assert!(!Verb::Repair.waits_for_pacman());
}
