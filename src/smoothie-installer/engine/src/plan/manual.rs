use smoothie_install_proto::DeletedPartition;
use smoothie_install_proto::Region;

use super::beside_gates::round_down_mib;
use super::beside_gates::round_up_mib;
use crate::scan::DiskSurvey;
use crate::scan::ScannedDisk;
use crate::scan::Survey;
use crate::state::PlanRefusal;
use crate::units::MIB;

pub(super) fn deleted_of(
    disk: &ScannedDisk,
    ds: &DiskSurvey,
    survey: &Survey,
    numbers: &[u32],
) -> Result<Vec<DeletedPartition>, PlanRefusal> {
    let mut wanted = numbers.to_vec();
    wanted.sort_unstable();
    wanted.dedup();
    wanted
        .into_iter()
        .map(|number| {
            let part = ds.part(number).ok_or(PlanRefusal::NotOffered)?;
            if let Some(why) = survey.beside.in_use_refusal(&disk.view.path, &part.path) {
                return Err(PlanRefusal::Refused(why));
            }
            Ok(DeletedPartition {
                number,
                partuuid: part.partuuid.clone(),
                start_bytes: part.start_bytes,
                size_bytes: part.size_bytes,
            })
        })
        .collect()
}

pub(super) fn once_deleted(ds: &DiskSurvey, deleted: &[DeletedPartition]) -> DiskSurvey {
    let mut left = ds.clone();
    if deleted.is_empty() {
        return left;
    }
    let gone = |number: u32| deleted.iter().any(|partition| partition.number == number);
    left.parts.retain(|part| !gone(part.number));
    left.neighbours.retain(|(number, _)| !gone(*number));
    let esp_is_there = |partuuid: &str| left.parts.iter().any(|part| part.partuuid == partuuid);
    if left
        .windows_esp
        .as_ref()
        .is_some_and(|esp| !esp_is_there(&esp.partuuid))
    {
        left.windows_esp = None;
    }
    left.regions = free_regions(&left);
    left
}

pub(super) fn region_at(ds: &DiskSurvey, at_bytes: u64) -> Option<Region> {
    ds.regions
        .iter()
        .find(|region| {
            let end = region.start_bytes + region.size_bytes;
            round_up_mib(at_bytes) >= region.start_bytes && at_bytes < end
        })
        .copied()
}

fn free_regions(ds: &DiskSurvey) -> Vec<Region> {
    let mut taken: Vec<(u64, u64)> = ds
        .parts
        .iter()
        .map(|part| (part.start_bytes, part.start_bytes + part.size_bytes))
        .collect();
    taken.sort_unstable();
    let mut regions = Vec::new();
    let mut cursor = MIB;
    let end = ds.last_usable_end;
    for (start, stop) in taken.into_iter().chain([(end, end)]) {
        let from = round_up_mib(cursor);
        let to = round_down_mib(start.min(end));
        if to > from {
            regions.push(Region {
                start_bytes: from,
                size_bytes: to - from,
            });
        }
        cursor = cursor.max(stop);
    }
    regions
}
