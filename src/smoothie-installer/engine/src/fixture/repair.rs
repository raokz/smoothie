use serde::Deserialize;
use smoothie_install_proto::DiskEffect;
use smoothie_install_proto::FoundSmoothie;
use smoothie_install_proto::Progress;
use smoothie_install_proto::RepairJob;
use smoothie_install_proto::Secret;
use smoothie_install_proto::UndoPoint;
use smoothie_install_proto::UndoWhen;
use smoothie_install_proto::UnlockedSmoothie;
use tokio::time;

use super::steps::FixtureSteps;
use crate::state::ProgressSink;
use crate::state::RepairSteps;
use crate::state::TerminalClose;
use crate::state::UnlockFailed;
use crate::state::VtSink;
use crate::steps::StepError;
use smoothie_install_proto::ErrorCode;

const REINSTALL_UNITS: u64 = 100;
const REINSTALL_TICKS: u64 = 20;
const FIRST_FREE_CONSOLE: u8 = 3;

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct RepairFile {
    pub(super) found: Vec<FoundSmoothie>,
    pub(super) passphrase: String,
    pub(super) hibernated: bool,
    pub(super) undo_points: Vec<UndoPoint>,
    pub(super) fails: Option<RepairJob>,
}

impl FixtureSteps {
    async fn repair_task(
        &self,
        job: RepairJob,
        smoothie: &UnlockedSmoothie,
    ) -> Result<UnlockedSmoothie, StepError> {
        time::sleep(self.timing.step()).await;
        if self.repair.fails == Some(job) {
            return Err(StepError {
                code: ErrorCode::ToolFailed,
                disk_effect: DiskEffect::Untouched,
                detail: None,
            });
        }
        Ok(smoothie.clone())
    }
}

impl RepairSteps for FixtureSteps {
    async fn find_smoothie(&self) -> Result<Vec<FoundSmoothie>, StepError> {
        time::sleep(self.timing.scan()).await;
        Ok(self.repair.found.clone())
    }

    async fn unlock(
        &self,
        smoothie: &FoundSmoothie,
        secret: Option<&Secret>,
    ) -> Result<UnlockedSmoothie, UnlockFailed> {
        time::sleep(self.timing.step()).await;
        let opens = !smoothie.encrypted
            || secret.is_some_and(|secret| secret.expose() == self.repair.passphrase);
        if !opens {
            return Err(UnlockFailed::WrongSecret);
        }
        Ok(UnlockedSmoothie {
            disk: smoothie.disk.clone(),
            hibernated: self.repair.hibernated,
            undo_points: self.repair.undo_points.clone(),
        })
    }

    async fn fix_startup(
        &self,
        smoothie: &UnlockedSmoothie,
    ) -> Result<UnlockedSmoothie, StepError> {
        self.repair_task(RepairJob::FixStartup, smoothie).await
    }

    async fn undo_to(
        &self,
        smoothie: &UnlockedSmoothie,
        _snapshot: u32,
        _when: UndoWhen,
    ) -> Result<UnlockedSmoothie, StepError> {
        self.repair_task(RepairJob::UndoToSnapshot, smoothie).await
    }

    async fn reinstall_keeping_files(
        &self,
        smoothie: &UnlockedSmoothie,
        progress: ProgressSink<'_>,
    ) -> Result<UnlockedSmoothie, StepError> {
        for tick in 1..=REINSTALL_TICKS {
            time::sleep(self.timing.tick()).await;
            progress(Progress {
                done: REINSTALL_UNITS * tick / REINSTALL_TICKS,
                total: REINSTALL_UNITS,
            });
        }
        self.repair_task(RepairJob::ReinstallKeepFiles, smoothie)
            .await
    }

    async fn open_terminal(
        &self,
        _smoothie: &UnlockedSmoothie,
        opened_on: VtSink<'_>,
        close: TerminalClose,
    ) -> Result<(), StepError> {
        time::sleep(self.timing.step()).await;
        opened_on(FIRST_FREE_CONSOLE);
        close.await.ok();
        time::sleep(self.timing.tick()).await;
        Ok(())
    }

    async fn lock(&self, _smoothie: &UnlockedSmoothie) -> Result<(), StepError> {
        time::sleep(self.timing.tick()).await;
        Ok(())
    }
}
