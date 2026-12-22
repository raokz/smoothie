use smoothie_install_proto::BitlockerAck;
use smoothie_install_proto::Contents;
use smoothie_install_proto::Disk;
use smoothie_install_proto::DiskId;
use smoothie_install_proto::Machine;
use smoothie_install_proto::PlanKind;

pub(super) fn surviving_bitlocker(
    machine: &Machine,
    target: &DiskId,
    kind: PlanKind,
) -> Option<BitlockerAck> {
    let erased = |disk: &Disk| kind == PlanKind::Whole && disk.id == *target;
    let volumes: Vec<String> = machine
        .disks
        .iter()
        .filter(|disk| !erased(disk))
        .flat_map(|disk| &disk.partitions)
        .filter(|partition| partition.contents == Contents::BitLocker)
        .map(|partition| partition.path.clone())
        .collect();
    (!volumes.is_empty()).then_some(BitlockerAck { volumes })
}
