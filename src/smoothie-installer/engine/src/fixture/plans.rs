use sha2::Digest;
use sha2::Sha256;
use smoothie_install_proto::Availability;
use smoothie_install_proto::BesideKind;
use smoothie_install_proto::BesidePlan;
use smoothie_install_proto::BootPlace;
use smoothie_install_proto::DeletedPartition;
use smoothie_install_proto::Disk;
use smoothie_install_proto::DiskId;
use smoothie_install_proto::HomeChoice;
use smoothie_install_proto::HomeFs;
use smoothie_install_proto::HomeVolume;
use smoothie_install_proto::Machine;
use smoothie_install_proto::Partition;
use smoothie_install_proto::PartitionRole;
use smoothie_install_proto::Plan;
use smoothie_install_proto::PlanBody;
use smoothie_install_proto::PlanChoices;
use smoothie_install_proto::PlanKind;
use smoothie_install_proto::PlanOptions;
use smoothie_install_proto::PlannedHome;
use smoothie_install_proto::PlannedPartition;
use smoothie_install_proto::PlannedShrink;
use smoothie_install_proto::Refusal;
use smoothie_install_proto::Region;
use smoothie_install_proto::ShrinkFs;
use smoothie_install_proto::SystemKind;
use smoothie_install_proto::TypedWord;
use uuid::Uuid;

use crate::plan::Fingerprint;
use crate::plan::PartitionExtent;
use crate::plan::PlanError;
use crate::plan::TableSeen;
use crate::plan::plan_whole_disk;
use crate::scan::DeviceNumber;
use crate::scan::ScannedDisk;
use crate::scan::XBOOTLDR_TYPE;
use crate::state::PlanRefusal;
use crate::state::PlanRequest;
use crate::state::ShrinkBounds;
use crate::units;
use crate::units::MIB;

const FIXTURE_DISK_MAJOR: u32 = 259;
const BOOT_BYTES: u64 = 2048 * MIB;
const ROOT_MIN_BYTES: u64 = 30 * 1024 * MIB;
const BACKUP_GPT_BYTES: u64 = MIB;
const ROOT_X86_64_TYPE: &str = "4f68bce3-e8cd-4db1-96e7-fbcaf984b709";
const XBOOTLDR_NAME: &str = "smoothie-boot";
const ROOT_NAME_WHILE_INSTALLING: &str = "smoothie-installing";

pub(super) fn plan_for(machine: &Machine, request: &PlanRequest) -> Result<Plan, PlanRefusal> {
    let (index, disk) = machine
        .disks
        .iter()
        .enumerate()
        .find(|(_, disk)| disk.id == request.disk && disk.sequence == Some(request.sequence))
        .ok_or(PlanRefusal::DiskGone)?;
    let plan = match &request.kind {
        PlanKind::Whole => whole(index, disk, request.encrypt)?,
        PlanKind::Shrink {
            partition,
            keeps_bytes,
        } => shrink(disk, *partition, *keeps_bytes, request.encrypt)?,
        PlanKind::FreeSpace { region } => free_space(disk, *region, request.encrypt)?,
        PlanKind::Manual { delete, at_bytes } => manual(disk, delete, *at_bytes, request.encrypt)?,
    };
    let mut body = plan.body;
    smaller_root(&mut body, request.options.root_bytes)?;
    choose(machine, &mut body, &request.options)?;
    Ok(sealed(body))
}

fn smaller_root(body: &mut PlanBody, wanted: Option<u64>) -> Result<(), PlanRefusal> {
    let (Some(wanted), Some(root)) = (wanted, body.partitions.last_mut()) else {
        return Ok(());
    };
    if !(ROOT_MIN_BYTES..=root.size_bytes).contains(&wanted) {
        return Err(PlanRefusal::Refused(Refusal::NoRoom {
            need_bytes: wanted.max(ROOT_MIN_BYTES),
            have_bytes: root.size_bytes,
        }));
    }
    root.size_bytes = wanted / MIB * MIB;
    Ok(())
}

fn choose(
    machine: &Machine,
    body: &mut PlanBody,
    options: &PlanOptions,
) -> Result<(), PlanRefusal> {
    let on_disk = |id: &DiskId, sequence: u64| {
        machine
            .disks
            .iter()
            .find(|disk| disk.id == *id && disk.sequence == Some(sequence))
            .ok_or(PlanRefusal::DiskGone)
    };
    let home = match &options.home {
        HomeChoice::Inside => None,
        HomeChoice::Disk { disk, sequence } => {
            let disk = on_disk(disk, *sequence)?;
            if disk.id == body.disk {
                return Err(PlanRefusal::NotOffered);
            }
            if !disk.partitions.is_empty() {
                body.typed_word = Some(TypedWord::Erase);
            }
            let volume = HomeVolume::WholeDisk {
                partition: PlannedPartition {
                    role: PartitionRole::Home,
                    ..root_partition(1, MIB, disk.size_bytes - MIB - BACKUP_GPT_BYTES)
                },
                luks_uuid: body.encrypt.then(|| Uuid::new_v4().to_string()),
                signature: disk.signature.clone(),
                lost: disk.partitions.clone(),
                seen: String::new(),
            };
            Some(home_on(disk, *sequence, volume))
        }
        HomeChoice::Keep {
            disk,
            sequence,
            partition,
        } => {
            let disk = on_disk(disk, *sequence)?;
            let partition = disk
                .partitions
                .iter()
                .find(|kept| kept.number == Some(*partition) && kept.can_be_home)
                .ok_or(PlanRefusal::NotOffered)?;
            let volume = HomeVolume::Kept {
                partition: partition.clone(),
                partuuid: Uuid::new_v4().to_string(),
                fs: HomeFs::Ext4,
            };
            Some(home_on(disk, *sequence, volume))
        }
    };
    let erased = home
        .as_ref()
        .filter(|home| matches!(home.volume, HomeVolume::WholeDisk { .. }))
        .map(|home| home.disk.clone());
    body.choices = PlanChoices {
        swap: options.swap,
        home,
        starts_windows: windows_elsewhere(machine, &body.disk, erased.as_ref()),
    };
    Ok(())
}

fn windows_elsewhere(machine: &Machine, target: &DiskId, erased: Option<&DiskId>) -> bool {
    machine
        .disks
        .iter()
        .filter(|disk| disk.id != *target && Some(&disk.id) != erased)
        .flat_map(|disk| &disk.partitions)
        .filter_map(|partition| partition.system.as_ref())
        .any(|system| system.kind == SystemKind::Windows)
}

fn home_on(disk: &Disk, sequence: u64, volume: HomeVolume) -> PlannedHome {
    PlannedHome {
        disk: disk.id.clone(),
        sequence,
        path: disk.path.clone(),
        model: disk.model.clone(),
        size_bytes: disk.size_bytes,
        volume,
    }
}

fn manual(disk: &Disk, delete: &[u32], at_bytes: u64, encrypt: bool) -> Result<Plan, PlanRefusal> {
    let (lost, kept): (Vec<Partition>, Vec<Partition>) = disk
        .partitions
        .iter()
        .cloned()
        .partition(|partition| partition.number.is_some_and(|n| delete.contains(&n)));
    let before = |at: u64| {
        kept.iter()
            .map(|partition| partition.start_bytes + partition.size_bytes)
            .filter(|end| *end <= at)
            .max()
            .unwrap_or(MIB)
    };
    let after = kept
        .iter()
        .map(|partition| partition.start_bytes)
        .filter(|start| *start > at_bytes)
        .min()
        .unwrap_or(disk.size_bytes - BACKUP_GPT_BYTES);
    let start = before(at_bytes).next_multiple_of(MIB);
    let end = after / MIB * MIB;
    let have_bytes = end.saturating_sub(start);
    if have_bytes < BOOT_BYTES + ROOT_MIN_BYTES {
        return Err(PlanRefusal::Refused(Refusal::NoRoom {
            need_bytes: BOOT_BYTES + ROOT_MIN_BYTES,
            have_bytes,
        }));
    }
    let partitions = new_partitions(disk, start, end)?;
    let mut body = beside_body(disk, encrypt, partitions, None);
    body.typed_word = (!lost.is_empty()).then_some(TypedWord::Erase);
    if let Some(beside) = &mut body.beside {
        beside.neighbours = kept
            .iter()
            .filter_map(|partition| partition.system.clone())
            .collect();
        beside.deleted = lost
            .iter()
            .map(|partition| DeletedPartition {
                number: partition.number.unwrap_or_default(),
                partuuid: Uuid::new_v4().to_string(),
                start_bytes: partition.start_bytes,
                size_bytes: partition.size_bytes,
            })
            .collect();
        beside.kept = kept;
    }
    body.lost = lost;
    Ok(sealed(body))
}

fn whole(index: usize, disk: &Disk, encrypt: bool) -> Result<Plan, PlanRefusal> {
    let device_number = DeviceNumber {
        major: FIXTURE_DISK_MAJOR,
        minor: u32::try_from(index).map_err(|_| PlanRefusal::CantRead)?,
    };
    let scanned = ScannedDisk {
        view: disk.clone(),
        device_number,
    };
    let partitions = disk
        .partitions
        .iter()
        .map(|partition| {
            Some(PartitionExtent {
                number: partition.number?,
                start_bytes: partition.start_bytes,
                size_bytes: partition.size_bytes,
            })
        })
        .collect::<Option<Vec<_>>>()
        .ok_or(PlanRefusal::CantRead)?;
    let fingerprint = Fingerprint {
        device_number,
        disk_seq: disk.sequence.ok_or(PlanRefusal::DiskChanged)?,
        size_bytes: disk.size_bytes,
        logical_sector_bytes: disk.logical_sector_bytes,
        physical_sector_bytes: disk.physical_sector_bytes,
        table: TableSeen::Gpt { partitions },
        table_sha256: units::hex(&Sha256::digest(disk.id.0.as_bytes())),
    };
    plan_whole_disk(&scanned, &fingerprint, encrypt, None).map_err(|error| match error {
        PlanError::Refused(why) => PlanRefusal::Refused(why),
        PlanError::Mismatch => PlanRefusal::DiskChanged,
        PlanError::StaleKernelView | PlanError::NoRoom => PlanRefusal::CantRead,
    })
}

fn shrink(disk: &Disk, number: u32, keeps_bytes: u64, encrypt: bool) -> Result<Plan, PlanRefusal> {
    let bounds = shrink_bounds(disk, number)?;
    let shrunk = disk
        .partitions
        .iter()
        .find(|partition| partition.number == Some(number))
        .ok_or(PlanRefusal::DiskChanged)?;
    if !(bounds.min_keep_bytes..=bounds.max_keep_bytes).contains(&keeps_bytes) {
        return Err(PlanRefusal::Refused(Refusal::NoRoom {
            need_bytes: shrunk.size_bytes.saturating_sub(bounds.max_keep_bytes),
            have_bytes: shrunk.size_bytes.saturating_sub(keeps_bytes),
        }));
    }
    let start = (shrunk.start_bytes + keeps_bytes).next_multiple_of(MIB);
    let end = room_end(disk, shrunk.start_bytes);
    let partitions = new_partitions(disk, start, end)?;
    let planned = PlannedShrink {
        partition: number,
        partuuid: Uuid::new_v4().to_string(),
        path: shrunk.path.clone(),
        fs: ShrinkFs::Ntfs,
        start_bytes: shrunk.start_bytes,
        old_size_bytes: shrunk.size_bytes,
        new_fs_bytes: keeps_bytes,
        new_size_bytes: start - shrunk.start_bytes,
        checked_superblock: None,
    };
    Ok(sealed(beside_body(
        disk,
        encrypt,
        partitions,
        Some(planned),
    )))
}

fn free_space(disk: &Disk, region: Region, encrypt: bool) -> Result<Plan, PlanRefusal> {
    let offered = disk.beside.iter().any(|option| {
        option.kind == BesideKind::FreeSpace { region }
            && option.availability == Availability::Available
    });
    if !offered {
        return Err(PlanRefusal::NotOffered);
    }
    let start = region.start_bytes.next_multiple_of(MIB);
    let end = (region.start_bytes + region.size_bytes) / MIB * MIB;
    let partitions = new_partitions(disk, start, end)?;
    Ok(sealed(beside_body(disk, encrypt, partitions, None)))
}

fn new_partitions(disk: &Disk, start: u64, end: u64) -> Result<Vec<PlannedPartition>, PlanRefusal> {
    let root_start = start + BOOT_BYTES;
    let root_bytes = end
        .checked_sub(root_start)
        .filter(|bytes| *bytes > 0)
        .ok_or(PlanRefusal::CantRead)?;
    let highest = disk
        .partitions
        .iter()
        .filter_map(|partition| partition.number)
        .max();
    let first_free = highest.unwrap_or_default() + 1;
    Ok(vec![
        boot_partition(first_free, start),
        root_partition(first_free + 1, root_start, root_bytes),
    ])
}

fn beside_body(
    disk: &Disk,
    encrypt: bool,
    partitions: Vec<PlannedPartition>,
    shrink: Option<PlannedShrink>,
) -> PlanBody {
    PlanBody {
        disk: disk.id.clone(),
        path: disk.path.clone(),
        model: disk.model.clone(),
        size_bytes: disk.size_bytes,
        typed_word: shrink.is_some().then_some(TypedWord::Shrink),
        encrypt,
        partitions,
        esp_volume_id: format!("{:08x}", Uuid::new_v4().as_fields().0),
        luks_uuid: encrypt.then(|| Uuid::new_v4().to_string()),
        signature: disk.signature.clone(),
        lost: Vec::new(),
        beside: Some(BesidePlan {
            boot: BootPlace::WindowsEsp {
                partuuid: Uuid::new_v4().to_string(),
                path: disk
                    .partitions
                    .first()
                    .map(|partition| partition.path.clone())
                    .unwrap_or_default(),
            },
            shrink,
            neighbours: disk
                .partitions
                .iter()
                .filter_map(|partition| partition.system.clone())
                .collect(),
            kept: disk.partitions.clone(),
            deleted: Vec::new(),
        }),
        choices: PlanChoices::default(),
    }
}

pub(super) fn shrink_bounds(disk: &Disk, number: u32) -> Result<ShrinkBounds, PlanRefusal> {
    for option in &disk.beside {
        let BesideKind::Shrink {
            partition,
            min_keep_bytes,
            max_keep_bytes,
            ..
        } = option.kind
        else {
            continue;
        };
        if partition != number {
            continue;
        }
        return match &option.availability {
            Availability::Available => Ok(ShrinkBounds {
                min_keep_bytes,
                max_keep_bytes,
            }),
            Availability::Refused { why } => Err(PlanRefusal::Refused(why.clone())),
        };
    }
    Err(PlanRefusal::NotOffered)
}

fn room_end(disk: &Disk, shrunk_start: u64) -> u64 {
    let next_start = disk
        .partitions
        .iter()
        .map(|partition| partition.start_bytes)
        .filter(|start| *start > shrunk_start)
        .min();
    let end = next_start.unwrap_or(disk.size_bytes - BACKUP_GPT_BYTES);
    end / MIB * MIB
}

fn boot_partition(number: u32, start_bytes: u64) -> PlannedPartition {
    PlannedPartition {
        number,
        role: PartitionRole::Xbootldr,
        start_bytes,
        size_bytes: BOOT_BYTES,
        type_guid: XBOOTLDR_TYPE.to_owned(),
        name: XBOOTLDR_NAME.to_owned(),
        partuuid: Uuid::new_v4().to_string(),
        no_auto: false,
    }
}

fn root_partition(number: u32, start_bytes: u64, size_bytes: u64) -> PlannedPartition {
    PlannedPartition {
        number,
        role: PartitionRole::Root,
        start_bytes,
        size_bytes,
        type_guid: ROOT_X86_64_TYPE.to_owned(),
        name: ROOT_NAME_WHILE_INSTALLING.to_owned(),
        partuuid: Uuid::new_v4().to_string(),
        no_auto: true,
    }
}

fn sealed(body: PlanBody) -> Plan {
    let canonical =
        serde_json::to_vec(&body).expect("a plan holds only strings, numbers and bools");
    let digest = units::hex(&Sha256::digest(&canonical));
    Plan { body, digest }
}
