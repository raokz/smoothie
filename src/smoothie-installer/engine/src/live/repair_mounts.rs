use std::io;
use std::path::Path;
use std::path::PathBuf;

use smoothie_install_proto::PlanBody;
use smoothie_install_proto::UnlockedSmoothie;
use tokio::io::AsyncReadExt;

use super::install_log::described;
use super::live_steps::LiveSteps;
use super::repair_disk;
use super::repair_disk::SmoothieDisk;
use super::repair_disk::left_untouched;
use super::repair_disk::refused;
use super::repair_disk::untouched;
use super::tools::CRYPTSETUP;
use super::tools::QUICK;
use super::work_mount;
use super::work_mount::Mounting;
use super::write_access;
use crate::repair::hibernation;
use crate::repair::history;
use crate::runner::ToolCall;
use crate::steps::StepError;
use crate::steps::format::MAPPER_NAME;
use crate::steps::nodes;
use crate::steps::target;
use crate::steps::target::InstalledDisk;
use crate::steps::target::TargetSystem;
use crate::steps::target::boot_files;
use crate::steps::tool;
use smoothie_install_proto::ErrorCode;

pub(super) const READ_ONLY_TOP: &str = "repair-top";
pub(super) const WRITABLE_TOP: &str = "repair-rw";
pub(super) const IMAGE_ROOT: &str = "repair-image";
const TARGET_FOLDER: &str = "target";
const READ_ONLY_TOP_OPTIONS: &str = "ro,rescue=nologreplay,subvolid=5";
const HISTORY: &str = "@boot-state/history.json";
const SWAP_IN_TOP: &str = "@swap/swapfile";
const HIBERNATE_LOCATION: &str =
    "firmware/efi/efivars/HibernateLocation-8cf2644b-4b0b-428f-9387-6d876050dc67";

pub(super) struct Writable {
    pub(super) smoothie: SmoothieDisk,
    pub(super) disk: InstalledDisk,
    pub(super) plan: PlanBody,
    pub(super) target: TargetSystem,
}

impl LiveSteps {
    pub(super) async fn unmount_if_mounted(&self, at: &Path) -> Result<(), StepError> {
        work_mount::unmount_if_mounted(&self.ctx, at, &untouched()).await
    }

    pub(super) async fn released(&self) -> Result<(), StepError> {
        for folder in [TARGET_FOLDER, IMAGE_ROOT, WRITABLE_TOP, READ_ONLY_TOP] {
            self.unmount_if_mounted(&self.ctx.work_dir.join(folder))
                .await?;
        }
        let mapper = nodes::mapper_path(MAPPER_NAME);
        if Path::new(&mapper).exists() {
            let close = ToolCall::write(CRYPTSETUP, &["close", MAPPER_NAME], QUICK);
            tool::succeeded(&self.ctx.runner, &close, &untouched()).await?;
        }
        if Path::new(&mapper).exists() {
            return Err(refused(
                ErrorCode::VerifyFailed,
                format!("{mapper} is still open"),
            ));
        }
        let mut flipped = self.repair_writable.lock().await;
        write_access::back_to_read_only(&self.ctx, &flipped, &untouched()).await?;
        flipped.clear();
        Ok(())
    }

    pub(super) async fn released_before_unlock(&self) {
        if let Err(error) = self.released().await {
            self.log.line(&format!(
                "letting go of an earlier repair before unlocking: {}",
                described(&error)
            ));
        }
    }

    pub(super) fn hibernate_location_set(&self) -> bool {
        self.ctx.system.sys.join(HIBERNATE_LOCATION).exists()
    }

    pub(super) async fn mount_read_only(&self, smoothie: &SmoothieDisk) -> Result<(), StepError> {
        let device = opened_root(smoothie);
        let top = Mounting {
            device: &device,
            fs: "btrfs",
            options: READ_ONLY_TOP_OPTIONS,
        };
        work_mount::mount_in_work(&self.ctx, READ_ONLY_TOP, top, &untouched()).await?;
        Ok(())
    }

    fn read_only_top(&self) -> PathBuf {
        self.ctx.work_dir.join(READ_ONLY_TOP)
    }

    pub(super) async fn looked_at(&self, smoothie: &SmoothieDisk) -> UnlockedSmoothie {
        let top = self.read_only_top();
        let undo_points = match tokio::fs::read_to_string(top.join(HISTORY)).await {
            Ok(json) => history::undo_points(&json).unwrap_or_else(|error| {
                self.log
                    .line(&format!("reading the update history: {error}"));
                Vec::new()
            }),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(error) => {
                self.log
                    .line(&format!("reading the update history: {error}"));
                Vec::new()
            }
        };
        UnlockedSmoothie {
            disk: smoothie.view.id.clone(),
            hibernated: self.hibernate_location_set() || self.swap_holds_an_image(&top).await,
            undo_points,
        }
    }

    async fn swap_holds_an_image(&self, top: &Path) -> bool {
        let mut header = vec![0; hibernation::SWAP_HEADER_BYTES];
        let read = async {
            let mut swap = tokio::fs::File::open(top.join(SWAP_IN_TOP)).await?;
            swap.read_exact(&mut header).await
        };
        match read.await {
            Ok(_) => hibernation::swap_holds_an_image(&header),
            Err(error) if error.kind() == io::ErrorKind::NotFound => false,
            Err(error) => {
                self.log.line(&format!(
                    "the swap file can't be read ({error}), so Smoothie counts as hibernated"
                ));
                true
            }
        }
    }

    pub(super) async fn writable(
        &self,
        unlocked: &UnlockedSmoothie,
    ) -> Result<Writable, StepError> {
        let smoothie = repair_disk::the_smoothie(&self.ctx, &unlocked.disk).await?;
        if unlocked.hibernated || self.hibernate_location_set() {
            return Err(refused(
                ErrorCode::ToolFailed,
                "Smoothie is hibernated on this disk".to_owned(),
            ));
        }
        self.unmount_if_mounted(&self.read_only_top()).await?;
        let devices = [
            smoothie.view.path.as_str(),
            smoothie.root.node.as_str(),
            smoothie.esp.node.as_str(),
        ];
        let flipped = write_access::made_writable(&self.ctx, &devices, &untouched()).await?;
        self.repair_writable.lock().await.extend(flipped);
        let (mut disk, plan) = repair_disk::installed_disk(&self.ctx, &smoothie).await?;
        let target = target::mount_target(&self.ctx, &disk)
            .await
            .map_err(left_untouched)?;
        disk.starts_windows =
            Path::new(&target.host_path(&boot_files::windows_entry_path(&disk.esp))).exists();
        Ok(Writable {
            smoothie,
            disk,
            plan,
            target,
        })
    }

    pub(super) async fn done_writing(
        &self,
        writable: &Writable,
        before: &UnlockedSmoothie,
        result: Result<(), StepError>,
    ) -> Result<UnlockedSmoothie, StepError> {
        let unmounted = self
            .unmount_if_mounted(Path::new(writable.target.root()))
            .await;
        let after = match self.mount_read_only(&writable.smoothie).await {
            Ok(()) => self.looked_at(&writable.smoothie).await,
            Err(error) => {
                self.log.line(&format!(
                    "mounting Smoothie read-only again after the repair: {}",
                    described(&error)
                ));
                before.clone()
            }
        };
        result?;
        unmounted?;
        Ok(after)
    }
}

pub(super) fn opened_root(smoothie: &SmoothieDisk) -> String {
    if smoothie.luks_uuid.is_some() {
        nodes::mapper_path(MAPPER_NAME)
    } else {
        smoothie.root.node.clone()
    }
}
