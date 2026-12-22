use std::sync::Arc;

use sha2::Digest;
use sha2::Sha256;
use smoothie_install_proto::Availability;
use smoothie_install_proto::Contents;
use smoothie_install_proto::DiskId;
use smoothie_install_proto::HomeChoice;
use smoothie_install_proto::HomeFs;
use smoothie_install_proto::HomeVolume;
use smoothie_install_proto::PartitionRole;
use smoothie_install_proto::PlanBody;
use smoothie_install_proto::PlanChoices;
use smoothie_install_proto::PlanOptions;
use smoothie_install_proto::PlannedHome;
use smoothie_install_proto::PlannedPartition;
use smoothie_install_proto::Refusal;
use smoothie_install_proto::SwapChoice;
use smoothie_install_proto::TypedWord;
use uuid::Uuid;

use super::Fingerprint;
use super::beside_gates::part_unclean;
use super::whole_disk::FIRST_PARTITION_AT;
use super::whole_disk::check_same_disk;
use super::whole_disk::last_usable_byte_end;
use crate::journal::RootName;
use crate::scan::DiskSurvey;
use crate::scan::PartFacts;
use crate::scan::Scan;
use crate::scan::ScannedDisk;
use crate::scan::Survey;
use crate::scan::SystemView;
use crate::state::PlanRefusal;
use crate::steps::DiskReads;
use crate::units;
use crate::units::MIB;

const HOME_TYPE: &str = "933ac7e1-2eb4-4f13-b844-0e14e2aef915";
const HOME_NAME: &str = "smoothie-home";
const LEFT_BESIDE_SWAP_BYTES: u64 = 24 * 1024 * MIB;
const SMALLEST_SWAP_BYTES: u64 = 512 * MIB;

pub(super) struct Reading<'plan> {
    pub(super) scan: &'plan Scan,
    pub(super) survey: &'plan Survey,
    pub(super) disks: Arc<dyn DiskReads>,
    pub(super) system: SystemView,
}

pub(super) async fn settle(
    body: &mut PlanBody,
    options: &PlanOptions,
    reading: &Reading<'_>,
) -> Result<(), PlanRefusal> {
    let swap = swap_that_fits(options.swap, root_bytes(body))?;
    let home = match &options.home {
        HomeChoice::Inside => None,
        HomeChoice::Disk { disk, sequence } => {
            Some(home_on_a_disk(body, reading, disk, *sequence).await?)
        }
        HomeChoice::Keep {
            disk,
            sequence,
            partition,
        } => Some(home_kept(body, reading, (disk, *sequence), *partition)?),
    };
    if home.as_ref().is_some_and(loses_something) {
        body.typed_word = Some(TypedWord::Erase);
    }
    let erased = home
        .as_ref()
        .filter(|home| home.erases_a_disk())
        .map(|home| home.disk.clone());
    body.choices = PlanChoices {
        swap,
        starts_windows: windows_stays_elsewhere(body, reading, erased.as_ref()),
        home,
    };
    Ok(())
}

pub(super) fn starts_windows_unasked(body: &PlanBody, scan: &Scan) -> bool {
    scan.disks
        .iter()
        .filter(|disk| disk.view.id != body.disk)
        .flat_map(|disk| &disk.view.partitions)
        .any(|partition| match &partition.contents {
            Contents::BitLocker => true,
            Contents::Filesystem { fs, .. } => fs == "ntfs",
            _ => false,
        })
}

fn root_bytes(body: &PlanBody) -> u64 {
    body.partitions
        .iter()
        .find(|partition| partition.role == PartitionRole::Root)
        .map_or(0, |partition| partition.size_bytes)
}

fn swap_that_fits(swap: SwapChoice, root_bytes: u64) -> Result<SwapChoice, PlanRefusal> {
    let SwapChoice::Size { bytes } = swap else {
        return Ok(swap);
    };
    let bytes = bytes / MIB * MIB;
    if bytes < SMALLEST_SWAP_BYTES {
        return Err(PlanRefusal::NotOffered);
    }
    let need_bytes = bytes.saturating_add(LEFT_BESIDE_SWAP_BYTES);
    if need_bytes > root_bytes {
        return Err(PlanRefusal::Refused(Refusal::NoRoom {
            need_bytes,
            have_bytes: root_bytes,
        }));
    }
    Ok(SwapChoice::Size { bytes })
}

fn loses_something(home: &PlannedHome) -> bool {
    match &home.volume {
        HomeVolume::WholeDisk {
            signature, lost, ..
        } => signature.is_some() || !lost.is_empty(),
        HomeVolume::Kept { .. } => false,
    }
}

async fn home_on_a_disk(
    body: &PlanBody,
    reading: &Reading<'_>,
    disk: &DiskId,
    sequence: u64,
) -> Result<PlannedHome, PlanRefusal> {
    if *disk == body.disk {
        return Err(PlanRefusal::NotOffered);
    }
    let (_, scanned) = reading
        .scan
        .find_again(disk, sequence, None)
        .ok_or(PlanRefusal::DiskGone)?;
    if let Availability::Refused { why } = &scanned.view.whole {
        return Err(PlanRefusal::Refused(why.clone()));
    }
    let of_reading = (
        scanned.clone(),
        reading.system.clone(),
        Arc::clone(&reading.disks),
    );
    let fingerprint =
        tokio::task::spawn_blocking(move || of_reading.2.fingerprint(&of_reading.0, &of_reading.1))
            .await
            .map_err(|_| PlanRefusal::CantRead)?
            .map_err(|_| PlanRefusal::DiskChanged)?;
    check_same_disk(scanned, &fingerprint).map_err(|_| PlanRefusal::DiskChanged)?;
    let view = &scanned.view;
    Ok(PlannedHome {
        disk: view.id.clone(),
        sequence,
        path: view.path.clone(),
        model: view.model.clone(),
        size_bytes: view.size_bytes,
        volume: HomeVolume::WholeDisk {
            partition: home_partition(&fingerprint).ok_or(PlanRefusal::DiskChanged)?,
            luks_uuid: body.encrypt.then(|| Uuid::new_v4().to_string()),
            signature: view.signature.clone(),
            lost: view.partitions.clone(),
            seen: seen_hash(&fingerprint),
        },
    })
}

fn home_partition(fingerprint: &Fingerprint) -> Option<PlannedPartition> {
    let end = last_usable_byte_end(fingerprint)? / MIB * MIB;
    Some(PlannedPartition {
        number: 1,
        role: PartitionRole::Home,
        start_bytes: FIRST_PARTITION_AT,
        size_bytes: end.checked_sub(FIRST_PARTITION_AT)?,
        type_guid: HOME_TYPE.to_owned(),
        name: HOME_NAME.to_owned(),
        partuuid: Uuid::new_v4().to_string(),
        no_auto: true,
    })
}

fn seen_hash(fingerprint: &Fingerprint) -> String {
    let canonical = serde_json::to_vec(fingerprint)
        .expect("a fingerprint holds only strings, numbers and lists of them");
    units::hex(&Sha256::digest(&canonical))
}

#[must_use]
pub(crate) fn same_home_disk(scanned: &ScannedDisk, fingerprint: &Fingerprint, seen: &str) -> bool {
    check_same_disk(scanned, fingerprint).is_ok()
        && scanned.view.whole == Availability::Available
        && seen_hash(fingerprint) == seen
}

fn home_kept(
    body: &PlanBody,
    reading: &Reading<'_>,
    disk: (&DiskId, u64),
    number: u32,
) -> Result<PlannedHome, PlanRefusal> {
    let on_target = *disk.0 == body.disk;
    let kept_there = body.beside.as_ref().is_some_and(|beside| {
        beside
            .kept
            .iter()
            .any(|partition| partition.number == Some(number))
            && beside
                .shrink
                .as_ref()
                .is_none_or(|shrink| shrink.partition != number)
    });
    if on_target && !kept_there {
        return Err(PlanRefusal::NotOffered);
    }
    let (index, scanned) = reading
        .scan
        .find_again(disk.0, disk.1, None)
        .ok_or(PlanRefusal::DiskGone)?;
    let partition = scanned
        .view
        .partitions
        .iter()
        .find(|partition| partition.number == Some(number) && partition.can_be_home)
        .ok_or(PlanRefusal::NotOffered)?;
    let part = reading.survey.disks[index]
        .part(number)
        .ok_or(PlanRefusal::NotOffered)?;
    let fs = home_fs(part).ok_or(PlanRefusal::NotOffered)?;
    let view = &scanned.view;
    Ok(PlannedHome {
        disk: view.id.clone(),
        sequence: disk.1,
        path: view.path.clone(),
        model: view.model.clone(),
        size_bytes: view.size_bytes,
        volume: HomeVolume::Kept {
            partition: partition.clone(),
            partuuid: part.partuuid.clone(),
            fs,
        },
    })
}

fn home_fs(part: &PartFacts) -> Option<HomeFs> {
    match &part.contents {
        Contents::Filesystem { fs, .. } => HomeFs::of(fs),
        _ => None,
    }
}

pub(super) fn can_be_home(
    disk: &ScannedDisk,
    ds: &DiskSurvey,
    survey: &Survey,
    part: &PartFacts,
) -> bool {
    let a_system = ds
        .neighbours
        .iter()
        .any(|(number, _)| *number == part.number)
        || [RootName::Installing, RootName::Finished]
            .iter()
            .any(|name| name.as_str() == part.name);
    let one_device = match &part.btrfs {
        Some(Ok(btrfs)) => btrfs.num_devices == 1,
        Some(Err(_)) => false,
        None => true,
    };
    home_fs(part).is_some()
        && !a_system
        && one_device
        && !ds.hibernate_location_set
        && part_unclean(part).is_none()
        && survey
            .beside
            .refusal(&disk.view.path, Some(&part.path))
            .is_none()
}

fn windows_stays_elsewhere(
    body: &PlanBody,
    reading: &Reading<'_>,
    erased_home: Option<&DiskId>,
) -> bool {
    let shares_the_esp = matches!(
        body.beside.as_ref().map(|beside| &beside.boot),
        Some(smoothie_install_proto::BootPlace::WindowsEsp { .. })
    );
    if shares_the_esp {
        return false;
    }
    reading
        .scan
        .disks
        .iter()
        .zip(&reading.survey.disks)
        .filter(|(disk, _)| Some(&disk.view.id) != erased_home)
        .filter(|(disk, _)| disk.view.id != body.disk || body.beside.is_some())
        .any(|(_, surveyed)| {
            surveyed
                .windows_esp
                .as_ref()
                .is_some_and(|esp| esp.has_windows && !is_deleted(body, &esp.partuuid))
        })
}

fn is_deleted(body: &PlanBody, partuuid: &str) -> bool {
    body.beside.as_ref().is_some_and(|beside| {
        beside
            .deleted
            .iter()
            .any(|deleted| deleted.partuuid.eq_ignore_ascii_case(partuuid))
    })
}
