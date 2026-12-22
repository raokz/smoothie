use std::fmt::Write;
use std::time::Duration;

use smoothie_install_proto::DiskEffect;
use smoothie_install_proto::ErrorCode;
use smoothie_install_proto::PlannedPartition;

use super::StepError;
use super::sfdisk_dump::SfdiskTable;
use super::tool;
use crate::runner::PARTX;
use crate::runner::Runner;
use crate::runner::SFDISK;
use crate::runner::ToolCall;
use crate::runner::UDEVADM;
use crate::table::no_auto_sfdisk_attribute;
use crate::table::sectors;

pub(super) const TOOL_TIMEOUT: Duration = Duration::from_mins(1);
const SETTLE_TIMEOUT: Duration = Duration::from_secs(40);
const SETTLE_WAIT: &str = "--timeout=30";
pub(super) const GPT_HEADER: &str = "label: gpt\nunit: sectors\n\n";

pub(super) fn partition_line(partition: &PlannedPartition, sector_bytes: u64) -> Option<String> {
    let start = sectors(partition.start_bytes, sector_bytes)?;
    let size = sectors(partition.size_bytes, sector_bytes)?;
    let mut line = format!(
        "start={start}, size={size}, type={}, uuid={}, name=\"{}\"",
        partition.type_guid.to_ascii_uppercase(),
        partition.partuuid.to_ascii_uppercase(),
        partition.name
    );
    if partition.no_auto {
        write!(line, ", attrs=\"{}\"", no_auto_sfdisk_attribute())
            .expect("writing to a String never fails");
    }
    line.push('\n');
    Some(line)
}

pub(super) fn resize_line(start: u64, size: u64) -> String {
    format!("start={start}, size={size}\n")
}

pub(super) async fn write_table<R: Runner>(
    runner: &R,
    disk_path: &str,
    script: String,
    effect: &DiskEffect,
) -> Result<(), StepError> {
    let call = ToolCall::write(
        SFDISK,
        &[
            "--lock=yes",
            "--wipe",
            "always",
            "--wipe-partitions",
            "always",
            disk_path,
        ],
        TOOL_TIMEOUT,
    )
    .with_input(script);
    tool::succeeded(runner, &call, effect).await?;
    Ok(())
}

/// A partition that doesn't exist yet gets the number its line names: `-N` alone puts it in the
/// table's first free slot, which is another one once a partition before it was deleted.
fn partition_path(disk_path: &str, number: u32) -> String {
    if disk_path.ends_with(|last: char| last.is_ascii_digit()) {
        format!("{disk_path}p{number}")
    } else {
        format!("{disk_path}{number}")
    }
}

pub(super) async fn write_partition<R: Runner>(
    runner: &R,
    disk_path: &str,
    number: u32,
    line: String,
    effect: &DiskEffect,
) -> Result<(), StepError> {
    let line = format!("{} : {line}", partition_path(disk_path, number));
    let number = number.to_string();
    let call = ToolCall::write(
        SFDISK,
        &["--lock=yes", "--no-reread", "-N", &number, disk_path],
        TOOL_TIMEOUT,
    )
    .with_input(line);
    tool::succeeded(runner, &call, effect).await?;
    Ok(())
}

pub(super) async fn delete_partition<R: Runner>(
    runner: &R,
    disk_path: &str,
    number: u32,
    effect: &DiskEffect,
) -> Result<(), StepError> {
    let number = number.to_string();
    let call = ToolCall::write(
        SFDISK,
        &["--lock=yes", "--no-reread", "--delete", disk_path, &number],
        TOOL_TIMEOUT,
    );
    tool::succeeded(runner, &call, effect).await?;
    Ok(())
}

pub(super) async fn dump<R: Runner>(
    runner: &R,
    disk_path: &str,
    effect: &DiskEffect,
    unreadable: ErrorCode,
) -> Result<SfdiskTable, StepError> {
    let call = ToolCall::new(SFDISK, &["--json", disk_path], TOOL_TIMEOUT);
    let output = tool::succeeded(runner, &call, effect).await?;
    SfdiskTable::parse(&output.stdout).map_err(|error| {
        StepError::new(unreadable, effect.clone()).with_line(format!("sfdisk --json: {error}"))
    })
}

pub(super) async fn tell_kernel<R: Runner>(
    runner: &R,
    disk_path: &str,
    effect: &DiskEffect,
) -> Result<(), StepError> {
    let update = ToolCall::write(PARTX, &["--update", disk_path], TOOL_TIMEOUT);
    tool::succeeded(runner, &update, effect).await?;
    let settle = ToolCall::new(UDEVADM, &["settle", SETTLE_WAIT], SETTLE_TIMEOUT);
    tool::succeeded(runner, &settle, effect).await?;
    Ok(())
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "tests stop at the first surprise")]
mod tests {
    use std::process::Command;

    use tempfile::NamedTempFile;

    use super::*;
    use crate::runner::RealRunner;
    use crate::steps::disk_ledger::NOTHING_IN_FLIGHT;
    use crate::table::Gpt;
    use crate::table::TableKind;
    use crate::table::read_table;

    const MIB: u64 = 1024 * 1024;
    const SECTOR: u64 = 512;
    const THREE_PARTITIONS: &str =
        "label: gpt\nsize=8MiB, name=efi\nsize=32MiB, name=old\nsize=8MiB, name=home\n";

    fn block_on<F: Future>(future: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(future)
    }

    async fn disk_with_a_gap(image: &NamedTempFile) -> Gpt {
        image.as_file().set_len(64 * MIB).unwrap();
        let path = image.path().to_str().unwrap();
        write_table(
            &RealRunner,
            path,
            THREE_PARTITIONS.to_owned(),
            &NOTHING_IN_FLIGHT,
        )
        .await
        .unwrap();
        delete_partition(&RealRunner, path, 2, &NOTHING_IN_FLIGHT)
            .await
            .unwrap();
        gpt_of(image)
    }

    fn gpt_of(image: &NamedTempFile) -> Gpt {
        let mut file = image.reopen().unwrap();
        match read_table(&mut file, SECTOR, 64 * MIB).unwrap().kind {
            TableKind::Gpt(gpt) => gpt,
            other => panic!("not a GPT: {other:?}"),
        }
    }

    #[test]
    fn a_new_partition_takes_its_planned_number_past_a_gap() {
        if Command::new(SFDISK).arg("--version").output().is_err() {
            return;
        }
        let image = NamedTempFile::new().unwrap();
        let path = image.path().to_str().unwrap();
        block_on(async {
            let before = disk_with_a_gap(&image).await;
            let line = "start=20480, size=8192, name=\"new\"\n".to_owned();
            write_partition(&RealRunner, path, 4, line, &NOTHING_IN_FLIGHT)
                .await
                .unwrap();
            let after = gpt_of(&image);
            let numbers: Vec<_> = after.entries.iter().map(|entry| entry.number).collect();
            assert_eq!(numbers, [1, 3, 4]);
            assert_eq!(after.entries[..2], before.entries[..]);
            assert_eq!(after.entries[2].name, "new");
        });
    }

    #[test]
    fn partitions_are_named_as_the_kernel_does() {
        assert_eq!(partition_path("/dev/vda", 4), "/dev/vda4");
        assert_eq!(partition_path("/dev/nvme0n1", 12), "/dev/nvme0n1p12");
    }

    #[test]
    fn resizing_changes_only_the_named_partition() {
        if Command::new(SFDISK).arg("--version").output().is_err() {
            return;
        }
        let image = NamedTempFile::new().unwrap();
        let path = image.path().to_str().unwrap();
        block_on(async {
            let before = disk_with_a_gap(&image).await;
            let start = before.entries[1].first_lba;
            write_partition(
                &RealRunner,
                path,
                3,
                resize_line(start, 8192),
                &NOTHING_IN_FLIGHT,
            )
            .await
            .unwrap();
            let after = gpt_of(&image);
            assert_eq!(after.entries.len(), 2);
            assert_eq!(after.entries[0], before.entries[0]);
            assert_eq!(after.entries[1].number, 3);
            assert_eq!(after.entries[1].name, "home");
            assert_eq!(after.entries[1].unique_guid, before.entries[1].unique_guid);
            assert_eq!(after.entries[1].last_lba, start + 8191);
        });
    }
}
