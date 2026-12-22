use std::sync::Arc;
use std::time::Duration;

use smoothie_install_proto::DiskEffect;
use smoothie_install_proto::ErrorCode;
use smoothie_install_proto::FailureReason;
use smoothie_install_proto::HomeVolume;
use smoothie_install_proto::Plan;
use smoothie_install_proto::PlannedHome;
use smoothie_install_proto::PlannedPartition;

use super::Argon2Cost;
use super::LuksCipher;
use super::StepContext;
use super::StepError;
use super::TemporaryKey;
use super::disk_ledger::DiskLedger;
use super::disk_ledger::DiskWork;
use super::disk_reads::fingerprint_now;
use super::disk_reads::table_now;
use super::failure::erased_and_unfinished;
use super::format::SECTOR_BYTES;
use super::keys::pbkdf_args;
use super::nodes;
use super::preflight::make_writable;
use super::sfdisk;
use super::target::home_volume::HOME_MAPPER_NAME;
use super::tool;
use crate::devices::Devices;
use crate::plan::same_home_disk;
use crate::runner::CRYPTSETUP;
use crate::runner::ChildFd;
use crate::runner::LockedBytes;
use crate::runner::MKFS_BTRFS;
use crate::runner::Runner;
use crate::runner::SecretKind;
use crate::runner::ToolCall;
use crate::runner::WIPEFS;
use crate::scan;
use crate::scan::ScannedDisk;
use crate::table::TableKind;
use crate::table::matches_planned;

const HOME_LABEL: &str = "smoothie-home";
const TOOL_TIMEOUT: Duration = Duration::from_mins(2);
const KEY_TIMEOUT: Duration = Duration::from_mins(3);
const PASSPHRASE_SLOT: &str = "0";
const KEY_FILE_SLOT: &str = "1";
const KEY_FILE_PBKDF: &str = "pbkdf2";
const KEY_FILE_ITERATIONS: &str = "1000";

pub struct HomeKeys<'install> {
    pub passphrase: &'install LockedBytes,
    pub cost: Option<Argon2Cost>,
}

struct HomeDisk<'plan> {
    home: &'plan PlannedHome,
    partition: &'plan PlannedPartition,
    luks_uuid: Option<&'plan str>,
    seen: &'plan str,
}

fn home_disk(plan: &Plan) -> Option<HomeDisk<'_>> {
    let home = plan.body.choices.home.as_ref()?;
    match &home.volume {
        HomeVolume::WholeDisk {
            partition,
            luks_uuid,
            seen,
            ..
        } => Some(HomeDisk {
            home,
            partition,
            luks_uuid: luks_uuid.as_deref(),
            seen,
        }),
        HomeVolume::Kept { .. } => None,
    }
}

pub async fn home_as_planned<R: Runner, D: Devices>(
    ctx: &StepContext<R, D>,
    plan: &Plan,
) -> Result<(), StepError> {
    let Some(home) = &plan.body.choices.home else {
        return Ok(());
    };
    let disk = scanned_home(ctx, home, &DiskEffect::Untouched).await?;
    match &home.volume {
        HomeVolume::WholeDisk { seen, .. } => {
            let fingerprint = fingerprint_now(&ctx.disks, &disk, &ctx.system).await?;
            if same_home_disk(&disk, &fingerprint, seen) {
                Ok(())
            } else {
                Err(changed(FailureReason::TableChanged, &DiskEffect::Untouched))
            }
        }
        HomeVolume::Kept {
            partition,
            partuuid,
            ..
        } => {
            let same_place = disk.view.partitions.iter().any(|now| {
                now.number == partition.number
                    && now.start_bytes == partition.start_bytes
                    && now.size_bytes == partition.size_bytes
                    && now.contents == partition.contents
            });
            let same_id = nodes::partition_by_partuuid(&ctx.system, partuuid)
                .is_ok_and(|node| Some(node.number) == partition.number);
            if same_place && same_id {
                Ok(())
            } else {
                Err(changed(FailureReason::TableChanged, &DiskEffect::Untouched))
            }
        }
    }
}

pub async fn make_home_disk<R: Runner, D: Devices>(
    ctx: &StepContext<R, D>,
    plan: &Plan,
    keys: Option<&HomeKeys<'_>>,
    ledger: &mut DiskLedger,
) -> Result<Option<TemporaryKey>, StepError> {
    let Some(disk) = home_disk(plan) else {
        return Ok(None);
    };
    let effect = erased_and_unfinished();
    let work = DiskWork::HomeDiskErased {
        path: disk.home.path.clone(),
    };
    close_mapper(ctx, &effect).await?;
    if !ledger.done().contains(&work) {
        erase_and_partition(ctx, &disk, ledger, work).await?;
    }
    let node = nodes::partuuid_path(&disk.partition.partuuid);
    let (device, key) = match (disk.luks_uuid, keys) {
        (None, _) => (node, None),
        (Some(uuid), Some(keys)) => {
            let key = encrypt_and_open(ctx, (&node, uuid), keys, &effect).await?;
            (nodes::mapper_path(HOME_MAPPER_NAME), Some(key))
        }
        (Some(_), None) => {
            return Err(StepError::new(ErrorCode::VerifyFailed, effect)
                .with_line("an encrypted home disk needs the passphrase"));
        }
    };
    let format = ToolCall::write(
        MKFS_BTRFS,
        &["--force", "--quiet", "--label", HOME_LABEL, &device],
        TOOL_TIMEOUT,
    );
    tool::succeeded(&ctx.runner, &format, &effect).await?;
    Ok(key)
}

pub async fn change_home_passphrase<R: Runner, D: Devices>(
    ctx: &StepContext<R, D>,
    plan: &Plan,
    previous: &LockedBytes,
    keys: &HomeKeys<'_>,
) -> Result<(), StepError> {
    let Some(disk) = home_disk(plan).filter(|disk| disk.luks_uuid.is_some()) else {
        return Ok(());
    };
    let node = nodes::partuuid_path(&disk.partition.partuuid);
    let mut args = vec![
        "luksChangeKey".to_owned(),
        "--key-slot".to_owned(),
        PASSPHRASE_SLOT.to_owned(),
    ];
    args.extend(pbkdf_args(keys.cost));
    args.extend([
        "--key-file".to_owned(),
        ChildFd::Three.path(),
        node,
        ChildFd::Four.path(),
    ]);
    let borrowed: Vec<&str> = args.iter().map(String::as_str).collect();
    let change = ToolCall::write(CRYPTSETUP, &borrowed, KEY_TIMEOUT)
        .with_secret(ChildFd::Three, SecretKind::PreviousPassphrase, previous)
        .with_secret(ChildFd::Four, SecretKind::Passphrase, keys.passphrase);
    tool::succeeded(&ctx.runner, &change, &erased_and_unfinished()).await?;
    Ok(())
}

async fn scanned_home<R: Runner, D: Devices>(
    ctx: &StepContext<R, D>,
    home: &PlannedHome,
    effect: &DiskEffect,
) -> Result<ScannedDisk, StepError> {
    let scan = scan::scan(&ctx.runner, &ctx.devices, &ctx.system)
        .await
        .map_err(|error| {
            StepError::new(ErrorCode::ToolFailed, effect.clone())
                .because(FailureReason::ScanFailed)
                .with_line(error.to_string())
        })?;
    scan.find_again(&home.disk, home.sequence, Some(&home.path))
        .map(|(_, disk)| disk.clone())
        .ok_or_else(|| changed(FailureReason::DiskGone, effect))
}

async fn erase_and_partition<R: Runner, D: Devices>(
    ctx: &StepContext<R, D>,
    disk: &HomeDisk<'_>,
    ledger: &mut DiskLedger,
    work: DiskWork,
) -> Result<(), StepError> {
    let effect = erased_and_unfinished();
    let scanned = scanned_home(ctx, disk.home, &effect).await?;
    let fingerprint = fingerprint_now(&ctx.disks, &scanned, &ctx.system).await?;
    if !same_home_disk(&scanned, &fingerprint, disk.seen) {
        return Err(changed(FailureReason::TableChanged, &effect));
    }
    let sector = scanned.view.logical_sector_bytes;
    let path = scanned.view.path.as_str();
    let line = sfdisk::partition_line(disk.partition, sector)
        .ok_or_else(|| changed(FailureReason::NotOnSectors, &effect))?;
    make_writable(ctx, path).await?;
    ledger.record(work);
    for partition in &scanned.view.partitions {
        make_writable(ctx, &partition.path).await?;
        wipe(ctx, &partition.path, &effect).await?;
    }
    wipe(ctx, path, &effect).await?;
    let script = format!("{}{line}", sfdisk::GPT_HEADER);
    sfdisk::write_table(&ctx.runner, path, script, &effect).await?;
    sfdisk::tell_kernel(&ctx.runner, path, &effect).await?;
    let read = table_now(&Arc::clone(&ctx.disks), path, &effect).await?;
    let as_planned = match read.kind {
        TableKind::Gpt(gpt) => matches!(
            gpt.entries.as_slice(),
            [entry] if matches_planned(entry, disk.partition, sector)
        ),
        _ => false,
    };
    let node_is_ours = nodes::partition_by_partuuid(&ctx.system, &disk.partition.partuuid)
        .is_ok_and(|node| format!("/dev/{}", node.disk_kernel_name) == path);
    if as_planned && node_is_ours {
        Ok(())
    } else {
        Err(StepError::new(ErrorCode::VerifyFailed, effect)
            .because(FailureReason::ReadBackDiffers)
            .with_line(format!("the table of {path} is not as planned")))
    }
}

async fn wipe<R: Runner, D: Devices>(
    ctx: &StepContext<R, D>,
    device: &str,
    effect: &DiskEffect,
) -> Result<(), StepError> {
    let call = ToolCall::write(WIPEFS, &["--all", "--lock=yes", device], TOOL_TIMEOUT);
    tool::succeeded(&ctx.runner, &call, effect).await?;
    Ok(())
}

async fn encrypt_and_open<R: Runner, D: Devices>(
    ctx: &StepContext<R, D>,
    volume: (&str, &str),
    keys: &HomeKeys<'_>,
    effect: &DiskEffect,
) -> Result<TemporaryKey, StepError> {
    let (node, uuid) = volume;
    let cipher = LuksCipher::of_this_machine(&ctx.system);
    let key_bits = cipher.key_bits().to_string();
    let sector_bytes = SECTOR_BYTES.to_string();
    let three = ChildFd::Three.path();
    let mut args: Vec<String> = [
        "luksFormat",
        "--batch-mode",
        "--type",
        "luks2",
        "--uuid",
        uuid,
        "--key-slot",
        PASSPHRASE_SLOT,
        "--cipher",
        cipher.name(),
        "--key-size",
        &key_bits,
        "--sector-size",
        &sector_bytes,
    ]
    .map(str::to_owned)
    .to_vec();
    args.extend(pbkdf_args(keys.cost));
    args.extend(["--key-file".to_owned(), three.clone(), node.to_owned()]);
    let borrowed: Vec<&str> = args.iter().map(String::as_str).collect();
    let format = ToolCall::write(CRYPTSETUP, &borrowed, KEY_TIMEOUT).with_secret(
        ChildFd::Three,
        SecretKind::Passphrase,
        keys.passphrase,
    );
    tool::succeeded(&ctx.runner, &format, effect).await?;
    let key = add_key_file(ctx, node, keys, effect).await?;
    let open = ToolCall::write(
        CRYPTSETUP,
        &[
            "open",
            "--type",
            "luks2",
            "--key-file",
            &three,
            "--allow-discards",
            "--persistent",
            node,
            HOME_MAPPER_NAME,
        ],
        KEY_TIMEOUT,
    )
    .with_secret(ChildFd::Three, SecretKind::HomeKey, key.bytes());
    tool::succeeded(&ctx.runner, &open, effect).await?;
    Ok(key)
}

async fn add_key_file<R: Runner, D: Devices>(
    ctx: &StepContext<R, D>,
    node: &str,
    keys: &HomeKeys<'_>,
    effect: &DiskEffect,
) -> Result<TemporaryKey, StepError> {
    let (three, four) = (ChildFd::Three.path(), ChildFd::Four.path());
    let key = TemporaryKey::generate().map_err(|error| {
        StepError::new(ErrorCode::ToolFailed, effect.clone())
            .because(FailureReason::MemoryNotLocked)
            .with_line(error.to_string())
    })?;
    let add = ToolCall::write(
        CRYPTSETUP,
        &[
            "luksAddKey",
            "--key-slot",
            KEY_FILE_SLOT,
            "--pbkdf",
            KEY_FILE_PBKDF,
            "--pbkdf-force-iterations",
            KEY_FILE_ITERATIONS,
            "--key-file",
            &three,
            node,
            &four,
        ],
        KEY_TIMEOUT,
    )
    .with_secret(ChildFd::Three, SecretKind::Passphrase, keys.passphrase)
    .with_secret(ChildFd::Four, SecretKind::HomeKey, key.bytes());
    tool::succeeded(&ctx.runner, &add, effect).await?;
    Ok(key)
}

async fn close_mapper<R: Runner, D: Devices>(
    ctx: &StepContext<R, D>,
    effect: &DiskEffect,
) -> Result<(), StepError> {
    let open = nodes::mapper_by_name(&ctx.system, HOME_MAPPER_NAME).map_err(|error| {
        StepError::new(ErrorCode::VerifyFailed, effect.clone())
            .with_line(format!("reading the mapping: {error}"))
    })?;
    if open.is_some() {
        let close = ToolCall::write(CRYPTSETUP, &["close", HOME_MAPPER_NAME], TOOL_TIMEOUT);
        tool::succeeded(&ctx.runner, &close, effect).await?;
    }
    Ok(())
}

fn changed(reason: FailureReason, effect: &DiskEffect) -> StepError {
    StepError::new(ErrorCode::DiskChanged, effect.clone()).because(reason)
}
