use smoothie_install_proto::HomeFs;
use smoothie_install_proto::HomeVolume;
use smoothie_install_proto::PlanBody;

use super::entries::Access;
use super::entries::Owner;
use super::entries::TargetEntry;
use crate::steps::nodes;
use crate::steps::target_mounts::MOUNT_OPTIONS;

pub const HOME_MOUNT_POINT: &str = "/home";
pub const HOME_MAPPER_NAME: &str = "home";
pub const CRYPTTAB: &str = "/etc/crypttab";
pub const HOME_KEY_FOLDER: &str = "/etc/cryptsetup-keys.d";
pub const HOME_KEY_FILE: &str = "/etc/cryptsetup-keys.d/home.key";
const PLAIN_OPTIONS: &str = "noatime";
const ROOT_ONLY_FOLDER: u32 = 0o700;
const ROOT_ONLY_FILE: u32 = 0o600;
const ROOT: Owner = Owner { uid: 0, gid: 0 };

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomePlace {
    pub partuuid: String,
    pub luks_uuid: Option<String>,
    pub fs: HomeFs,
    pub kept: bool,
}

impl HomePlace {
    #[must_use]
    pub fn of(plan: &PlanBody) -> Option<Self> {
        let home = plan.choices.home.as_ref()?;
        Some(match &home.volume {
            HomeVolume::WholeDisk {
                partition,
                luks_uuid,
                ..
            } => Self {
                partuuid: partition.partuuid.clone(),
                luks_uuid: luks_uuid.clone(),
                fs: HomeFs::Btrfs,
                kept: false,
            },
            HomeVolume::Kept { partuuid, fs, .. } => Self {
                partuuid: partuuid.clone(),
                luks_uuid: None,
                fs: *fs,
                kept: true,
            },
        })
    }

    #[must_use]
    pub fn partition_device(&self) -> String {
        nodes::partuuid_path(&self.partuuid)
    }

    #[must_use]
    pub fn device(&self) -> String {
        match self.luks_uuid {
            Some(_) => nodes::mapper_path(HOME_MAPPER_NAME),
            None => self.partition_device(),
        }
    }

    #[must_use]
    pub fn mount_options(&self) -> &'static str {
        if self.kept {
            PLAIN_OPTIONS
        } else {
            MOUNT_OPTIONS
        }
    }

    #[must_use]
    pub fn fstab_line(&self) -> String {
        let source = match self.luks_uuid {
            Some(_) => nodes::mapper_path(HOME_MAPPER_NAME),
            None => format!("PARTUUID={}", self.partuuid),
        };
        let check_order = u8::from(self.fs == HomeFs::Ext4) * 2;
        format!(
            "{source}\t{HOME_MOUNT_POINT}\t{}\t{}\t0 {check_order}\n",
            self.fs.name(),
            self.mount_options()
        )
    }

    #[must_use]
    pub fn crypttab(&self) -> Option<String> {
        self.luks_uuid
            .as_ref()
            .map(|uuid| format!("{HOME_MAPPER_NAME}\tUUID={uuid}\t{HOME_KEY_FILE}\tluks,discard\n"))
    }
}

#[must_use]
pub fn unlock_entries(crypttab: String, key: &[u8]) -> Vec<TargetEntry> {
    vec![
        TargetEntry::Directory {
            path: HOME_KEY_FOLDER.to_owned(),
            access: Access::Exact {
                mode: ROOT_ONLY_FOLDER,
                owner: ROOT,
            },
        },
        TargetEntry::File {
            path: HOME_KEY_FILE.to_owned(),
            contents: key.to_vec(),
            access: Access::Exact {
                mode: ROOT_ONLY_FILE,
                owner: ROOT,
            },
        },
        TargetEntry::File {
            path: CRYPTTAB.to_owned(),
            contents: crypttab.into_bytes(),
            access: Access::Exact {
                mode: ROOT_ONLY_FILE,
                owner: ROOT,
            },
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(fs: HomeFs, luks_uuid: Option<&str>, kept: bool) -> HomePlace {
        HomePlace {
            partuuid: "b0b0b0b0-0000-4000-8000-000000000009".to_owned(),
            luks_uuid: luks_uuid.map(str::to_owned),
            fs,
            kept,
        }
    }

    #[test]
    fn a_kept_home_is_mounted_by_its_partition_with_its_own_filesystem() {
        let kept = place(HomeFs::Ext4, None, true);
        assert_eq!(
            kept.fstab_line(),
            "PARTUUID=b0b0b0b0-0000-4000-8000-000000000009\t/home\text4\tnoatime\t0 2\n"
        );
        assert_eq!(kept.crypttab(), None);
    }

    #[test]
    fn an_encrypted_home_disk_opens_with_the_key_the_root_holds() {
        let disk = place(HomeFs::Btrfs, Some("5f1c1a52"), false);
        assert_eq!(disk.device(), "/dev/mapper/home");
        assert_eq!(
            disk.fstab_line(),
            format!("/dev/mapper/home\t/home\tbtrfs\t{MOUNT_OPTIONS}\t0 0\n")
        );
        assert_eq!(
            disk.crypttab().unwrap(),
            "home\tUUID=5f1c1a52\t/etc/cryptsetup-keys.d/home.key\tluks,discard\n"
        );
    }
}
