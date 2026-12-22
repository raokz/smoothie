use std::sync::Arc;

use smoothie_install_proto::DiskId;
use smoothie_install_proto::Plan;

use super::Fingerprint;
use super::FingerprintError;
use super::PlanError;
use super::plan_whole_disk;
use crate::devices::Devices;
use crate::runner::Runner;
use crate::scan;
use crate::scan::Scan;
use crate::scan::ScanError;
use crate::scan::SystemView;
use crate::steps::DiskReads;
use crate::steps::RealDiskReads;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChosenDisk {
    pub id: DiskId,
    pub sequence: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum FreshPlanError {
    #[error(transparent)]
    Scan(#[from] ScanError),
    #[error("disk {} is gone or was replugged", .0.0)]
    DiskGone(DiskId),
    #[error(transparent)]
    Fingerprint(#[from] FingerprintError),
    #[error(transparent)]
    Plan(#[from] PlanError),
    #[error("reading the disk was interrupted")]
    Interrupted,
}

pub async fn plan_whole_disk_now<R: Runner, D: Devices>(
    runner: &R,
    devices: &D,
    system: &SystemView,
    chosen: &ChosenDisk,
    encrypt: bool,
) -> Result<Plan, FreshPlanError> {
    let scan = scan::scan(runner, devices, system).await?;
    let fresh = whole_disk_now(
        scan,
        Arc::new(RealDiskReads),
        system,
        chosen,
        (encrypt, None),
    )
    .await?;
    Ok(fresh.plan)
}

pub(super) struct FreshPlan {
    pub(super) plan: Plan,
    pub(super) fingerprint: Fingerprint,
    pub(super) scan: Scan,
}

pub(super) async fn whole_disk_now(
    scan: Scan,
    disks: Arc<dyn DiskReads>,
    system: &SystemView,
    chosen: &ChosenDisk,
    choice: (bool, Option<u64>),
) -> Result<FreshPlan, FreshPlanError> {
    let scanned = scan
        .find_again(&chosen.id, chosen.sequence, None)
        .map(|(_, scanned)| scanned.clone())
        .ok_or_else(|| FreshPlanError::DiskGone(chosen.id.clone()))?;
    let reading = (scanned.clone(), system.clone());
    let fingerprint =
        tokio::task::spawn_blocking(move || disks.fingerprint(&reading.0, &reading.1))
            .await
            .map_err(|_| FreshPlanError::Interrupted)??;
    Ok(FreshPlan {
        plan: plan_whole_disk(&scanned, &fingerprint, choice.0, choice.1)?,
        fingerprint,
        scan,
    })
}
