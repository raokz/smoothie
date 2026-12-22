use std::time::Duration;

use smoothie_install_proto::FoundSmoothie;
use smoothie_install_proto::Secret;
use smoothie_install_proto::UndoWhen;
use smoothie_install_proto::UnlockedSmoothie;

use super::live_steps::LiveSteps;
use super::repair_disk;
use super::repair_disk::SmoothieDisk;
use super::repair_disk::refused;
use super::repair_disk::untouched;
use super::tools::CRYPTSETUP;
use super::write_access;
use crate::runner::ChildFd;
use crate::runner::LockedBytes;
use crate::runner::SecretKind;
use crate::runner::ToolCall;
use crate::state::ProgressSink;
use crate::state::RepairSteps;
use crate::state::TerminalClose;
use crate::state::UnlockFailed;
use crate::state::VtSink;
use crate::steps::StepError;
use crate::steps::format::MAPPER_NAME;
use crate::steps::tool;
use smoothie_install_proto::ErrorCode;

const UNLOCK_TIMEOUT: Duration = Duration::from_mins(2);
const WRONG_KEY: i32 = 2;

impl LiveSteps {
    async fn open_luks(
        &self,
        smoothie: &SmoothieDisk,
        secret: &Secret,
    ) -> Result<(), UnlockFailed> {
        let key = LockedBytes::copy_of(secret.expose().as_bytes()).map_err(|error| {
            UnlockFailed::Step(refused(
                ErrorCode::ToolFailed,
                format!("keeping the key out of swap: {error}"),
            ))
        })?;
        let open = ToolCall::write(
            CRYPTSETUP,
            &[
                "open",
                "--key-file",
                "/dev/fd/3",
                &smoothie.root.node,
                MAPPER_NAME,
            ],
            UNLOCK_TIMEOUT,
        )
        .with_secret(ChildFd::Three, SecretKind::Passphrase, &key);
        let flipped = write_access::made_writable(&self.ctx, &[&smoothie.root.node], &untouched())
            .await
            .map_err(UnlockFailed::Step)?;
        let opened = tool::finished(&self.ctx.runner, &open, &untouched()).await;
        write_access::back_to_read_only(&self.ctx, &flipped, &untouched())
            .await
            .map_err(UnlockFailed::Step)?;
        let output = opened.map_err(UnlockFailed::Step)?;
        match output.exit_code {
            0 => Ok(()),
            WRONG_KEY => Err(UnlockFailed::WrongSecret),
            code => Err(UnlockFailed::Step(refused(
                ErrorCode::ToolFailed,
                format!("cryptsetup open {} exited {code}", smoothie.root.node),
            ))),
        }
    }

    async fn opened_read_only(
        &self,
        smoothie: &SmoothieDisk,
        secret: Option<&Secret>,
    ) -> Result<UnlockedSmoothie, UnlockFailed> {
        if smoothie.luks_uuid.is_some() {
            let secret = secret.ok_or(UnlockFailed::WrongSecret)?;
            self.open_luks(smoothie, secret).await?;
        }
        if self.hibernate_location_set() {
            return Ok(UnlockedSmoothie {
                disk: smoothie.view.id.clone(),
                hibernated: true,
                undo_points: Vec::new(),
            });
        }
        self.mount_read_only(smoothie)
            .await
            .map_err(UnlockFailed::Step)?;
        Ok(self.looked_at(smoothie).await)
    }
}

impl RepairSteps for LiveSteps {
    async fn find_smoothie(&self) -> Result<Vec<FoundSmoothie>, StepError> {
        let found = repair_disk::all_smoothie(&self.ctx).await?;
        for smoothie in &found {
            self.log.line(&format!(
                "Smoothie is on {} ({})",
                smoothie.view.path, smoothie.root.node
            ));
        }
        Ok(found.iter().map(SmoothieDisk::found).collect())
    }

    async fn unlock(
        &self,
        found: &FoundSmoothie,
        secret: Option<&Secret>,
    ) -> Result<UnlockedSmoothie, UnlockFailed> {
        let smoothie = repair_disk::the_smoothie(&self.ctx, &found.disk)
            .await
            .map_err(UnlockFailed::Step)?;
        self.released_before_unlock().await;
        let unlocked = self.opened_read_only(&smoothie, secret).await?;
        self.log.line(&format!(
            "opened Smoothie on {} read-only: {} undo points{}",
            smoothie.view.path,
            unlocked.undo_points.len(),
            if unlocked.hibernated {
                ", hibernated"
            } else {
                ""
            }
        ));
        Ok(unlocked)
    }

    async fn fix_startup(
        &self,
        unlocked: &UnlockedSmoothie,
    ) -> Result<UnlockedSmoothie, StepError> {
        let writable = self.writable(unlocked).await?;
        let fixed = self.boot_and_check(&writable).await;
        self.done_writing(&writable, unlocked, fixed).await
    }

    async fn undo_to(
        &self,
        unlocked: &UnlockedSmoothie,
        snapshot: u32,
        when: UndoWhen,
    ) -> Result<UnlockedSmoothie, StepError> {
        let writable = self.writable(unlocked).await?;
        let armed = self.arm_undo(&writable.target, snapshot).await;
        if when == UndoWhen::Now && armed.is_ok() {
            self.log
                .line("the undo starts with the next start, which the engine asks for now");
        }
        self.done_writing(&writable, unlocked, armed).await
    }

    async fn reinstall_keeping_files(
        &self,
        unlocked: &UnlockedSmoothie,
        progress: ProgressSink<'_>,
    ) -> Result<UnlockedSmoothie, StepError> {
        self.reinstall(unlocked, progress).await
    }

    async fn open_terminal(
        &self,
        unlocked: &UnlockedSmoothie,
        opened_on: VtSink<'_>,
        close: TerminalClose,
    ) -> Result<(), StepError> {
        let writable = self.writable(unlocked).await?;
        let ran = self
            .shell_on_a_free_console(&writable.target, opened_on, close)
            .await;
        self.done_writing(&writable, unlocked, ran).await?;
        Ok(())
    }

    async fn lock(&self, unlocked: &UnlockedSmoothie) -> Result<(), StepError> {
        let smoothie = repair_disk::the_smoothie(&self.ctx, &unlocked.disk).await?;
        self.released().await?;
        self.log
            .line(&format!("closed Smoothie on {}", smoothie.view.path));
        Ok(())
    }
}
