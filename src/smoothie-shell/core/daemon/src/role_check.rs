use smoothie_core_proto::Role;
use tokio::fs;

use crate::options::Profile;
use crate::util::viewers;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RoleCheck {
    AsClaimed,
    ShellUnitOnly,
}

impl RoleCheck {
    #[must_use]
    pub(super) fn for_profile(profile: Profile) -> RoleCheck {
        match profile {
            Profile::Live => RoleCheck::ShellUnitOnly,
            Profile::Dev | Profile::Test => RoleCheck::AsClaimed,
        }
    }

    pub(super) async fn allows(self, role: Role, peer_pid: Option<u32>) -> bool {
        match (self, role) {
            (RoleCheck::AsClaimed, _) => true,
            (RoleCheck::ShellUnitOnly, Role::Ctl) => match peer_pid {
                Some(pid) => !runs_in_an_extension_unit(pid).await,
                None => true,
            },
            (RoleCheck::ShellUnitOnly, Role::Ui | Role::Locker) => {
                peer_pid.is_some() && viewers::shell_pid().await == peer_pid
            }
        }
    }
}

const EXTENSION_UNIT: &str = "/smoothie-ext@";

async fn runs_in_an_extension_unit(pid: u32) -> bool {
    match fs::read_to_string(format!("/proc/{pid}/cgroup")).await {
        Ok(cgroups) => names_an_extension_unit(&cgroups),
        Err(error) => {
            log::warn!("reading the cgroup of peer {pid}: {error}");
            true
        }
    }
}

fn names_an_extension_unit(cgroups: &str) -> bool {
    cgroups.lines().any(|line| line.contains(EXTENSION_UNIT))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn dev_and_test_cores_take_every_role_as_claimed() {
        for profile in [Profile::Dev, Profile::Test] {
            let check = RoleCheck::for_profile(profile);
            assert!(check.allows(Role::Ui, None).await);
            assert!(check.allows(Role::Locker, None).await);
        }
    }

    #[test]
    fn only_a_smoothie_ext_unit_counts_as_an_extension() {
        let extension = "0::/user.slice/user-1000.slice/user@1000.service/app.slice/\
                         app-smoothie\\x2dextensions.slice/app-smoothie\\x2dextensions-claude.slice/\
                         smoothie-ext@claude.service\n";
        let terminal = "0::/user.slice/user-1000.slice/user@1000.service/app.slice/\
                        app-com.mitchellh.ghostty.slice/app-ghostty-1.scope\n";
        assert!(names_an_extension_unit(extension));
        assert!(!names_an_extension_unit(terminal));
    }

    #[tokio::test]
    async fn a_live_core_lets_anyone_be_a_ctl_but_no_unknown_peer_the_shell() {
        let check = RoleCheck::for_profile(Profile::Live);
        assert!(check.allows(Role::Ctl, None).await);
        assert!(!check.allows(Role::Ui, None).await);
        assert!(!check.allows(Role::Locker, None).await);
    }
}
