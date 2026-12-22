use std::collections::HashMap;

use smoothie_install_proto::Availability;
use smoothie_install_proto::Contents;
use smoothie_install_proto::Disk;
use smoothie_install_proto::DiskId;
use smoothie_install_proto::Partition;
use smoothie_install_proto::Refusal;
use smoothie_install_proto::Transport;

use super::ScannedDisk;
use super::blkid::Signature;
use super::judge;
use super::judge::DiskFacts;
use super::lsblk::BlockNode;
use crate::devices::Devices;

const VIRTUAL_DISK: &str = "Virtual disk";
const UNNAMED_DISK: &str = "Unnamed disk";

pub(super) fn scanned_disk<D: Devices>(facts: &DiskFacts<'_, D>) -> ScannedDisk {
    let node = facts.node;
    let transport = transport_of(node);
    let view = Disk {
        beside: Vec::new(),
        id: id_of(node),
        path: node.path.clone(),
        model: model_of(node, transport).to_owned(),
        size_bytes: node.size,
        logical_sector_bytes: node.logical_sector,
        physical_sector_bytes: node.physical_sector,
        sequence: node.disk_seq,
        transport,
        removable: node.rm || transport == Transport::Usb,
        signature: match &facts.probes.disk {
            Some(Signature::Contents(contents)) => Some(contents.clone()),
            _ => None,
        },
        partitions: facts
            .probes
            .partitions
            .iter()
            .map(|(node, signature)| partition(node, signature.as_ref()))
            .collect(),
        whole: judge::whole_disk(facts),
    };
    ScannedDisk {
        view,
        device_number: node.device_number,
    }
}

pub(super) fn refuse_shared_ids(disks: &mut [ScannedDisk]) -> Vec<String> {
    let mut counts: HashMap<DiskId, usize> = HashMap::new();
    for disk in disks.iter() {
        *counts.entry(disk.view.id.clone()).or_default() += 1;
    }
    let mut refused = Vec::new();
    for disk in disks.iter_mut().filter(|disk| counts[&disk.view.id] > 1) {
        disk.view.whole = Availability::Refused {
            why: Refusal::SharedId,
        };
        refused.push(disk.view.path.clone());
    }
    refused
}

pub(super) fn sort_for_listing(disks: &mut [ScannedDisk]) {
    disks.sort_by(|first, second| {
        (first.view.removable, &first.view.path).cmp(&(second.view.removable, &second.view.path))
    });
}

fn partition(node: &BlockNode, signature: Option<&Signature>) -> Partition {
    Partition {
        system: None,
        can_be_home: false,
        path: node.path.clone(),
        number: node.partn,
        start_bytes: node.start_bytes().unwrap_or_default(),
        size_bytes: node.size,
        contents: match signature {
            Some(Signature::Contents(contents)) => contents.clone(),
            _ => Contents::Unknown,
        },
    }
}

fn id_of(node: &BlockNode) -> DiskId {
    let stable = match (&node.wwn, &node.serial) {
        (Some(wwn), _) => format!("wwn-{wwn}"),
        (None, Some(serial)) => format!("serial-{}", serial.trim()),
        (None, None) => format!("name-{}", node.kname),
    };
    DiskId(stable)
}

fn model_of(node: &BlockNode, transport: Transport) -> &str {
    match node.model.as_deref().map(str::trim) {
        Some(model) if !model.is_empty() => model,
        _ if transport == Transport::Virtio => VIRTUAL_DISK,
        _ => UNNAMED_DISK,
    }
}

fn transport_of(node: &BlockNode) -> Transport {
    match node.tran.as_deref() {
        Some("nvme") => Transport::Nvme,
        Some("sata" | "ata") => Transport::Sata,
        Some("usb") => Transport::Usb,
        Some("mmc") => Transport::Mmc,
        _ if node.kname.starts_with("vd") => Transport::Virtio,
        _ => Transport::Other,
    }
}
