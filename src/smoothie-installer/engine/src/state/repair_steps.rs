use smoothie_install_proto::FoundSmoothie;
use smoothie_install_proto::RepairJob;
use smoothie_install_proto::Secret;
use smoothie_install_proto::UndoWhen;
use smoothie_install_proto::UnlockedSmoothie;
use tokio::sync::oneshot;

use super::ProgressSink;
use crate::steps::StepError;

pub type VtSink<'report> = &'report (dyn Fn(u8) + Send + Sync);
pub type TerminalClose = oneshot::Receiver<()>;

pub trait RepairSteps: Send + Sync + 'static {
    fn find_smoothie(&self) -> impl Future<Output = Result<Vec<FoundSmoothie>, StepError>> + Send;
    fn unlock(
        &self,
        smoothie: &FoundSmoothie,
        secret: Option<&Secret>,
    ) -> impl Future<Output = Result<UnlockedSmoothie, UnlockFailed>> + Send;
    fn fix_startup(
        &self,
        smoothie: &UnlockedSmoothie,
    ) -> impl Future<Output = Result<UnlockedSmoothie, StepError>> + Send;
    fn undo_to(
        &self,
        smoothie: &UnlockedSmoothie,
        snapshot: u32,
        when: UndoWhen,
    ) -> impl Future<Output = Result<UnlockedSmoothie, StepError>> + Send;
    fn reinstall_keeping_files(
        &self,
        smoothie: &UnlockedSmoothie,
        progress: ProgressSink<'_>,
    ) -> impl Future<Output = Result<UnlockedSmoothie, StepError>> + Send;
    fn open_terminal(
        &self,
        smoothie: &UnlockedSmoothie,
        opened_on: VtSink<'_>,
        close: TerminalClose,
    ) -> impl Future<Output = Result<(), StepError>> + Send;
    fn lock(
        &self,
        smoothie: &UnlockedSmoothie,
    ) -> impl Future<Output = Result<(), StepError>> + Send;
}

#[derive(Debug)]
pub enum UnlockFailed {
    WrongSecret,
    Step(StepError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RepairOrder {
    FixStartup,
    UndoTo { snapshot: u32, when: UndoWhen },
    ReinstallKeepingFiles,
}

impl RepairOrder {
    #[must_use]
    pub(super) fn job(self) -> RepairJob {
        match self {
            Self::FixStartup => RepairJob::FixStartup,
            Self::UndoTo { .. } => RepairJob::UndoToSnapshot,
            Self::ReinstallKeepingFiles => RepairJob::ReinstallKeepFiles,
        }
    }
}
