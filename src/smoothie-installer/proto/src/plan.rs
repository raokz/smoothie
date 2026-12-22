use serde::Deserialize;
use serde::Serialize;

use crate::scan::Contents;
use crate::scan::DiskId;
use crate::scan::NamedSystem;
use crate::scan::Partition;
use crate::scan::Region;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    #[serde(flatten)]
    pub body: PlanBody,
    pub digest: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanBody {
    pub disk: DiskId,
    pub path: String,
    pub model: String,
    pub size_bytes: u64,
    pub typed_word: Option<TypedWord>,
    pub encrypt: bool,
    pub partitions: Vec<PlannedPartition>,
    pub esp_volume_id: String,
    pub luks_uuid: Option<String>,
    pub signature: Option<Contents>,
    pub lost: Vec<Partition>,
    #[serde(default)]
    pub beside: Option<BesidePlan>,
    #[serde(default)]
    pub choices: PlanChoices,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanOptions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root_bytes: Option<u64>,
    #[serde(default)]
    pub swap: SwapChoice,
    #[serde(default)]
    pub home: HomeChoice,
}

impl PlanOptions {
    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SwapChoice {
    #[default]
    Auto,
    None,
    Size {
        bytes: u64,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HomeChoice {
    #[default]
    Inside,
    Disk {
        disk: DiskId,
        sequence: u64,
    },
    Keep {
        disk: DiskId,
        sequence: u64,
        partition: u32,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanChoices {
    #[serde(default)]
    pub swap: SwapChoice,
    #[serde(default)]
    pub home: Option<PlannedHome>,
    #[serde(default)]
    pub starts_windows: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannedHome {
    pub disk: DiskId,
    pub sequence: u64,
    pub path: String,
    pub model: String,
    pub size_bytes: u64,
    pub volume: HomeVolume,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HomeVolume {
    WholeDisk {
        partition: PlannedPartition,
        luks_uuid: Option<String>,
        signature: Option<Contents>,
        lost: Vec<Partition>,
        seen: String,
    },
    Kept {
        partition: Partition,
        partuuid: String,
        fs: HomeFs,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HomeFs {
    Ext4,
    Xfs,
    Btrfs,
}

impl HomeFs {
    #[must_use]
    pub fn of(blkid_name: &str) -> Option<Self> {
        match blkid_name {
            "ext4" => Some(Self::Ext4),
            "xfs" => Some(Self::Xfs),
            "btrfs" => Some(Self::Btrfs),
            _ => None,
        }
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Ext4 => "ext4",
            Self::Xfs => "xfs",
            Self::Btrfs => "btrfs",
        }
    }
}

impl PlannedHome {
    #[must_use]
    pub fn erases_a_disk(&self) -> bool {
        matches!(self.volume, HomeVolume::WholeDisk { .. })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BesidePlan {
    pub boot: BootPlace,
    pub shrink: Option<PlannedShrink>,
    pub neighbours: Vec<NamedSystem>,
    pub kept: Vec<Partition>,
    #[serde(default)]
    pub deleted: Vec<DeletedPartition>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeletedPartition {
    pub number: u32,
    pub partuuid: String,
    pub start_bytes: u64,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BootPlace {
    OwnEsp,
    WindowsEsp { partuuid: String, path: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannedShrink {
    pub partition: u32,
    pub partuuid: String,
    pub path: String,
    pub fs: ShrinkFs,
    pub start_bytes: u64,
    pub old_size_bytes: u64,
    pub new_fs_bytes: u64,
    pub new_size_bytes: u64,
    pub checked_superblock: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShrinkFs {
    Ntfs,
    Ext4,
    Btrfs,
}

impl PlannedShrink {
    #[must_use]
    pub fn new_end_bytes(&self) -> u64 {
        self.start_bytes + self.new_size_bytes
    }

    #[must_use]
    pub fn old_end_bytes(&self) -> u64 {
        self.start_bytes + self.old_size_bytes
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TypedWord {
    #[serde(rename = "ERASE")]
    Erase,
    #[serde(rename = "SHRINK")]
    Shrink,
}

impl TypedWord {
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Erase => "ERASE",
            Self::Shrink => "SHRINK",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannedPartition {
    pub number: u32,
    pub role: PartitionRole,
    pub start_bytes: u64,
    pub size_bytes: u64,
    pub type_guid: String,
    pub name: String,
    pub partuuid: String,
    pub no_auto: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartitionRole {
    Esp,
    Xbootldr,
    Root,
    Home,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlanKind {
    Whole,
    FreeSpace { region: Region },
    Shrink { partition: u32, keeps_bytes: u64 },
    Manual { delete: Vec<u32>, at_bytes: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BitlockerAck {
    pub volumes: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_words_are_the_capitals_people_type() {
        for word in [TypedWord::Erase, TypedWord::Shrink] {
            let wire = serde_json::to_value(word).unwrap();
            assert_eq!(wire, word.word());
        }
    }

    #[test]
    fn no_word_goes_out_as_null() {
        let none: Option<TypedWord> = None;
        assert_eq!(serde_json::to_value(none).unwrap(), serde_json::Value::Null);
    }
}
