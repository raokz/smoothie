use smoothie_install_proto::BesidePlan;
use smoothie_install_proto::BootPlace;
use smoothie_install_proto::DeletedPartition;
use smoothie_install_proto::Partition;
use smoothie_install_proto::PartitionRole;
use smoothie_install_proto::Plan;
use smoothie_install_proto::PlanBody;
use smoothie_install_proto::PlanChoices;
use smoothie_install_proto::PlanKind;
use smoothie_install_proto::PlannedPartition;
use smoothie_install_proto::PlannedShrink;
use smoothie_install_proto::Region;
use smoothie_install_proto::ShrinkFs;
use smoothie_install_proto::TypedWord;
use uuid::Uuid;

use super::BesideState;
use super::Fingerprint;
use super::PartitionExtent;
use super::TableSeen;
use super::beside_gates::BOOT_BYTES;
use super::beside_gates::ROOT_MIN_BYTES;
use super::beside_gates::disk_refusal;
use super::beside_gates::is_linux_anything;
use super::beside_gates::round_down_mib;
use super::beside_gates::round_up_mib;
use super::beside_gates::shrink_judgement;
use super::beside_names::numbers_named;
use super::digest_of;
use super::manual::deleted_of;
use super::manual::once_deleted;
use super::manual::region_at;
use super::whole_disk::ESP_NAME;
use super::whole_disk::ROOT_X86_64_TYPE;
use super::whole_disk::check_same_disk;
use super::whole_disk::random_volume_id;
use super::whole_disk::root_size;
use crate::journal::RootName;
use crate::scan::DiskSurvey;
use crate::scan::ESP_TYPE;
use crate::scan::PartKind;
use crate::scan::SMOOTHIE_BOOT_NAME;
use crate::scan::ScannedDisk;
use crate::scan::Survey;
use crate::scan::XBOOTLDR_TYPE;
use crate::scan::normalised_id;
use crate::state::PlanRefusal;

const MAX_GPT_ENTRIES: u32 = 128;

pub(crate) struct Chosen {
    pub(crate) region: Region,
    pub(crate) shrink: Option<PlannedShrink>,
    pub(crate) deleted: Vec<DeletedPartition>,
}

struct Room {
    region: Region,
    wanted_root: Option<u64>,
}

impl Chosen {
    fn deletes(&self, number: Option<u32>) -> bool {
        self.deleted
            .iter()
            .any(|deleted| Some(deleted.number) == number)
    }
}

pub(crate) fn judge_choice(
    disk: &ScannedDisk,
    ds: &DiskSurvey,
    survey: &Survey,
    state: &BesideState,
    kind: &PlanKind,
) -> Result<Chosen, PlanRefusal> {
    let refusal_now = match kind {
        PlanKind::Manual { .. } => None,
        _ => disk_refusal(disk, ds, survey),
    };
    if let Some(why) = refusal_now {
        return Err(PlanRefusal::Refused(why));
    }
    match *kind {
        PlanKind::Whole => Err(PlanRefusal::NotOffered),
        PlanKind::Manual {
            ref delete,
            at_bytes,
        } => {
            let deleted = deleted_of(disk, ds, survey, delete)?;
            let left = once_deleted(ds, &deleted);
            if let Some(why) = disk_refusal(disk, &left, survey) {
                return Err(PlanRefusal::Refused(why));
            }
            let region = region_at(&left, at_bytes).ok_or(PlanRefusal::NotOffered)?;
            if let Some(why) = super::beside_gates::free_space_refusal(region) {
                return Err(PlanRefusal::Refused(why));
            }
            Ok(Chosen {
                region,
                shrink: None,
                deleted,
            })
        }
        PlanKind::FreeSpace { region } => {
            let region = ds
                .regions
                .iter()
                .find(|offered| **offered == region)
                .ok_or(PlanRefusal::NotOffered)?;
            if let Some(why) = super::beside_gates::free_space_refusal(*region) {
                return Err(PlanRefusal::Refused(why));
            }
            Ok(Chosen {
                region: *region,
                shrink: None,
                deleted: Vec::new(),
            })
        }
        PlanKind::Shrink {
            partition,
            keeps_bytes,
        } => judge_shrink(disk, ds, survey, state, partition, keeps_bytes),
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "each argument is a separate input of one call and no subset of them is passed around together"
)]
fn judge_shrink(
    disk: &ScannedDisk,
    ds: &DiskSurvey,
    survey: &Survey,
    state: &BesideState,
    partition: u32,
    keeps_bytes: u64,
) -> Result<Chosen, PlanRefusal> {
    let facts =
        shrink_judgement(disk, ds, survey, state, partition).map_err(PlanRefusal::Refused)?;
    if facts.needs_check {
        let stale = state.recall(&disk.view.id.0, partition).is_some();
        return Err(PlanRefusal::Refused(if stale {
            smoothie_install_proto::Refusal::ShrinkCheckStale
        } else {
            smoothie_install_proto::Refusal::ShrinkNotChecked
        }));
    }
    if keeps_bytes < facts.min_keep || keeps_bytes > facts.max_keep {
        return Err(PlanRefusal::NotOffered);
    }
    let part = ds.part(partition).ok_or(PlanRefusal::NotOffered)?;
    let new_size = round_up_mib(keeps_bytes);
    let new_fs = match facts.fs {
        ShrinkFs::Ntfs => keeps_bytes,
        ShrinkFs::Ext4 | ShrinkFs::Btrfs => {
            keeps_bytes / facts.fs_block_bytes * facts.fs_block_bytes
        }
    };
    let region_start = part.start_bytes + new_size;
    Ok(Chosen {
        region: Region {
            start_bytes: region_start,
            size_bytes: facts.region_end - region_start,
        },
        shrink: Some(PlannedShrink {
            partition,
            partuuid: part.partuuid.clone(),
            path: part.path.clone(),
            fs: facts.fs,
            start_bytes: part.start_bytes,
            old_size_bytes: part.size_bytes,
            new_fs_bytes: new_fs,
            new_size_bytes: new_size,
            checked_superblock: facts.checked_superblock,
        }),
        deleted: Vec::new(),
    })
}

pub(crate) fn boot_place(ds: &DiskSurvey) -> BootPlace {
    let esps = ds
        .parts
        .iter()
        .filter(|part| part.kind == PartKind::Esp)
        .count();
    let alone = !ds.parts.iter().any(is_linux_anything)
        && !ds.parts.iter().any(|part| part.kind == PartKind::Xbootldr);
    match &ds.windows_esp {
        Some(esp) if esp.shareable && alone && esps == 1 => BootPlace::WindowsEsp {
            partuuid: esp.partuuid.clone(),
            path: esp.path.clone(),
        },
        _ => BootPlace::OwnEsp,
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "each argument is a separate input of one call and no subset of them is passed around together"
)]
pub(crate) fn plan_beside(
    disk: &ScannedDisk,
    ds: &DiskSurvey,
    survey: &Survey,
    state: &BesideState,
    fingerprint: &Fingerprint,
    request: (&PlanKind, bool, Option<u64>),
) -> Result<Plan, PlanRefusal> {
    let (kind, encrypt, wanted_root) = request;
    check_same_disk(disk, fingerprint).map_err(|_| PlanRefusal::DiskChanged)?;
    if !table_matches(ds, fingerprint) {
        return Err(PlanRefusal::DiskChanged);
    }
    let chosen = judge_choice(disk, ds, survey, state, kind)?;
    let left = once_deleted(ds, &chosen.deleted);
    let boot = boot_place(&left);
    let room = Room {
        region: chosen.region,
        wanted_root,
    };
    let partitions = layout(ds, survey, &disk.view.path, &room, &boot)?;
    let view = &disk.view;
    let (lost, kept): (Vec<Partition>, Vec<Partition>) = view
        .partitions
        .iter()
        .cloned()
        .partition(|partition| chosen.deletes(partition.number));
    let typed_word = if chosen.shrink.is_some() {
        Some(TypedWord::Shrink)
    } else {
        (!lost.is_empty()).then_some(TypedWord::Erase)
    };
    let body = PlanBody {
        disk: view.id.clone(),
        path: view.path.clone(),
        model: view.model.clone(),
        size_bytes: view.size_bytes,
        typed_word,
        encrypt,
        partitions,
        esp_volume_id: fresh_volume_id(survey),
        luks_uuid: encrypt.then(|| fresh_uuid(survey)),
        signature: view.signature.clone(),
        lost,
        beside: Some(BesidePlan {
            boot,
            shrink: chosen.shrink,
            neighbours: left
                .neighbours
                .iter()
                .map(|(_, system)| system.clone())
                .collect(),
            kept,
            deleted: chosen.deleted,
        }),
        choices: PlanChoices::default(),
    };
    let digest = digest_of(&body, fingerprint);
    Ok(Plan { body, digest })
}

fn table_matches(ds: &DiskSurvey, fingerprint: &Fingerprint) -> bool {
    let TableSeen::Gpt { partitions } = &fingerprint.table else {
        return false;
    };
    let mut seen: Vec<PartitionExtent> = partitions.clone();
    seen.sort();
    let mut read: Vec<PartitionExtent> = ds
        .parts
        .iter()
        .map(|part| PartitionExtent {
            number: part.number,
            start_bytes: part.start_bytes,
            size_bytes: part.size_bytes,
        })
        .collect();
    read.sort();
    seen == read
}

fn layout(
    ds: &DiskSurvey,
    survey: &Survey,
    disk_path: &str,
    room: &Room,
    boot: &BootPlace,
) -> Result<Vec<PlannedPartition>, PlanRefusal> {
    let region = room.region;
    let root_start = region.start_bytes + BOOT_BYTES;
    let root_end = round_down_mib(region.start_bytes + region.size_bytes);
    let root_bytes = root_end.saturating_sub(root_start);
    if root_bytes < ROOT_MIN_BYTES {
        return Err(PlanRefusal::Refused(
            smoothie_install_proto::Refusal::NoRoom {
                need_bytes: BOOT_BYTES + ROOT_MIN_BYTES,
                have_bytes: region.size_bytes,
            },
        ));
    }
    let root_bytes = root_size(root_bytes, room.wanted_root).ok_or(PlanRefusal::Refused(
        smoothie_install_proto::Refusal::NoRoom {
            need_bytes: BOOT_BYTES + room.wanted_root.unwrap_or(0).max(ROOT_MIN_BYTES),
            have_bytes: region.size_bytes,
        },
    ))?;
    let named = numbers_named(survey, disk_path);
    let highest = ds.parts.iter().map(|part| part.number).max().unwrap_or(0);
    let mut numbers = (highest + 1..).filter(|number| !named.contains(number));
    let (Some(boot_number), Some(root_number)) = (numbers.next(), numbers.next()) else {
        return Err(PlanRefusal::DiskChanged);
    };
    if root_number > MAX_GPT_ENTRIES {
        return Err(PlanRefusal::Refused(
            smoothie_install_proto::Refusal::NoRoom {
                need_bytes: BOOT_BYTES + ROOT_MIN_BYTES,
                have_bytes: 0,
            },
        ));
    }
    let (role, type_guid, name) = match boot {
        BootPlace::OwnEsp => (PartitionRole::Esp, ESP_TYPE, ESP_NAME),
        BootPlace::WindowsEsp { .. } => {
            (PartitionRole::Xbootldr, XBOOTLDR_TYPE, SMOOTHIE_BOOT_NAME)
        }
    };
    Ok(vec![
        PlannedPartition {
            number: boot_number,
            role,
            start_bytes: region.start_bytes,
            size_bytes: BOOT_BYTES,
            type_guid: type_guid.to_owned(),
            name: name.to_owned(),
            partuuid: fresh_uuid(survey),
            no_auto: false,
        },
        PlannedPartition {
            number: root_number,
            role: PartitionRole::Root,
            start_bytes: root_start,
            size_bytes: root_bytes,
            type_guid: ROOT_X86_64_TYPE.to_owned(),
            name: RootName::Installing.as_str().to_owned(),
            partuuid: fresh_uuid(survey),
            no_auto: true,
        },
    ])
}

fn fresh_uuid(survey: &Survey) -> String {
    loop {
        let candidate = Uuid::new_v4().to_string();
        if !survey.seen_ids.contains(&normalised_id(&candidate)) {
            return candidate;
        }
    }
}

fn fresh_volume_id(survey: &Survey) -> String {
    loop {
        let candidate = format!("{:08x}", random_volume_id());
        if !survey.seen_ids.contains(&normalised_id(&candidate)) {
            return candidate;
        }
    }
}
