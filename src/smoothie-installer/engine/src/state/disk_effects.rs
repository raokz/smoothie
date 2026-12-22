use smoothie_install_proto::DiskChange;
use smoothie_install_proto::DiskEffect;

use super::Confirmed;

pub(super) fn installed(install: &Confirmed) -> DiskEffect {
    let body = &install.plan.body;
    let table = install
        .erases_the_disk()
        .then(|| DiskChange::PartitionTableWritten {
            disk: body.path.clone(),
        });
    let created = body
        .partitions
        .iter()
        .map(|partition| DiskChange::PartitionCreated {
            partuuid: partition.partuuid.clone(),
        });
    let deleted = body
        .beside
        .iter()
        .flat_map(|beside| &beside.deleted)
        .map(|partition| DiskChange::PartitionDeleted {
            partuuid: partition.partuuid.clone(),
        });
    let home_disk = body
        .choices
        .home
        .iter()
        .filter(|home| home.erases_a_disk())
        .map(|home| DiskChange::PartitionTableWritten {
            disk: home.path.clone(),
        });
    DiskEffect::ChangedSafely {
        changes: table
            .into_iter()
            .chain(home_disk)
            .chain(deleted)
            .chain(created)
            .collect(),
    }
}
