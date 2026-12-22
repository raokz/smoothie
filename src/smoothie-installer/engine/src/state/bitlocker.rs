use smoothie_install_proto::BitlockerAck;
use smoothie_install_proto::Contents;
use smoothie_install_proto::Disk;
use smoothie_install_proto::Machine;
use smoothie_install_proto::PlanBody;
use smoothie_install_proto::PlanKind;

pub(super) fn surviving_bitlocker(
    machine: &Machine,
    plan: &PlanBody,
    kind: &PlanKind,
) -> Option<BitlockerAck> {
    let home_disk = plan
        .choices
        .home
        .as_ref()
        .filter(|home| home.erases_a_disk())
        .map(|home| &home.disk);
    let erased = |disk: &Disk| {
        (*kind == PlanKind::Whole && disk.id == plan.disk) || Some(&disk.id) == home_disk
    };
    let deleted = |path: &str| plan.lost.iter().any(|lost| lost.path == path);
    let volumes: Vec<String> = machine
        .disks
        .iter()
        .filter(|disk| !erased(disk))
        .flat_map(|disk| &disk.partitions)
        .filter(|partition| partition.contents == Contents::BitLocker)
        .filter(|partition| !deleted(&partition.path))
        .map(|partition| partition.path.clone())
        .collect();
    (!volumes.is_empty()).then_some(BitlockerAck { volumes })
}
