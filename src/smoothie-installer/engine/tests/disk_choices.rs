#![expect(clippy::unwrap_used, reason = "tests stop at the first surprise")]

#[expect(
    dead_code,
    reason = "the scan and plan tests each use part of the shared rig"
)]
mod beside_support;

use std::sync::Arc;

use beside_support::BITLOCKER;
use beside_support::Ctx;
use beside_support::DiskSpec;
use beside_support::ESP_TYPE;
use beside_support::EXT4;
use beside_support::GIB;
use beside_support::LINUX_TYPE;
use beside_support::Rig;
use beside_support::VFAT;
use beside_support::block_on;
use beside_support::disk;
use beside_support::disk_of;
use beside_support::part;
use beside_support::partuuid;
use beside_support::plan_of;
use beside_support::scan_of;
use beside_support::windows_disk;
use smoothie_install_proto::BootPlace;
use smoothie_install_proto::DiskChange;
use smoothie_install_proto::DiskEffect;
use smoothie_install_proto::HomeChoice;
use smoothie_install_proto::HomeFs;
use smoothie_install_proto::HomeVolume;
use smoothie_install_proto::InstallKind;
use smoothie_install_proto::PlanKind;
use smoothie_install_proto::PlanOptions;
use smoothie_install_proto::Refusal;
use smoothie_install_proto::Step;
use smoothie_install_proto::SwapChoice;
use smoothie_install_proto::TypedWord;
use smoothie_installd::plan::ChosenDisk;
use smoothie_installd::plan::rejudge_beside;
use smoothie_installd::state::PlanRefusal;
use smoothie_installd::state::PlanRequest;
use smoothie_installd::steps::DiskLedger;
use smoothie_installd::steps::partition_beside;

const VDA: &str = "/dev/vda";
const VDB: &str = "/dev/vdb";
const HOME_DEVICE: &str = "/dev/vdb1";
const DISK_MIB: u64 = 256 * 1024;
const BLOCKS: u64 = 50 * 1024 * 256;
const FREE_BLOCKS: u64 = 25 * 1024 * 256;

fn empty_disk() -> DiskSpec {
    disk(VDA, DISK_MIB, Vec::new())
}

fn data_disk() -> DiskSpec {
    disk(
        VDB,
        100 * 1024,
        vec![part(1, 1, 50 * 1024, LINUX_TYPE, "data", EXT4)],
    )
}

fn beside_a_data_disk() -> Rig {
    let mut rig = Rig::new(vec![empty_disk(), data_disk()]);
    rig.ext(HOME_DEVICE, "clean", "", BLOCKS, FREE_BLOCKS);
    rig
}

fn whole(rig: &Rig, options: PlanOptions) -> PlanRequest {
    PlanRequest {
        options,
        ..rig.request(0, PlanKind::Whole)
    }
}

fn keep_the_data(rig: &Rig) -> HomeChoice {
    HomeChoice::Keep {
        disk: rig.specs[1].id(),
        sequence: rig.specs[1].sequence,
        partition: 1,
    }
}

fn in_place_of(rig: &Rig, number: u32) -> PlanRequest {
    let spec = rig.specs[0]
        .parts
        .iter()
        .find(|part| part.number == number)
        .unwrap();
    rig.request(
        0,
        PlanKind::Manual {
            delete: vec![number],
            at_bytes: spec.start,
        },
    )
}

fn windows_and_data() -> Rig {
    let mut spec = windows_disk(DISK_MIB, 100 * 1024, false);
    spec.parts.push(part(
        4,
        277 + 100 * 1024,
        80 * 1024,
        LINUX_TYPE,
        "old",
        EXT4,
    ));
    let mut rig = Rig::new(vec![spec]);
    rig.windows_ready();
    rig.ext("/dev/vda4", "clean", "", BLOCKS, FREE_BLOCKS);
    rig
}

fn chosen(rig: &Rig) -> ChosenDisk {
    ChosenDisk {
        id: rig.specs[0].id(),
        sequence: rig.specs[0].sequence,
    }
}

fn refused(result: Result<smoothie_install_proto::Plan, PlanRefusal>) -> PlanRefusal {
    result.expect_err("the plan is refused")
}

#[test]
fn a_chosen_size_leaves_the_rest_of_the_disk_free() {
    let mut rig = Rig::new(vec![empty_disk()]);
    let ctx = rig.context();
    let options = PlanOptions {
        root_bytes: Some(60 * GIB),
        ..PlanOptions::default()
    };
    let plan = plan_of(&ctx, &rig.state, &whole(&rig, options)).unwrap();
    assert_eq!(plan.body.partitions[1].size_bytes, 60 * GIB);
    let more_than_there_is = PlanOptions {
        root_bytes: Some(900 * GIB),
        ..PlanOptions::default()
    };
    assert!(plan_of(&ctx, &rig.state, &whole(&rig, more_than_there_is)).is_err());
}

#[test]
fn swap_must_leave_room_for_the_system() {
    let mut rig = Rig::new(vec![empty_disk()]);
    let ctx = rig.context();
    let sized = |bytes| PlanOptions {
        swap: SwapChoice::Size { bytes },
        ..PlanOptions::default()
    };
    let plan = plan_of(&ctx, &rig.state, &whole(&rig, sized(16 * GIB))).unwrap();
    assert_eq!(plan.body.choices.swap, SwapChoice::Size { bytes: 16 * GIB });
    let too_much = refused(plan_of(&ctx, &rig.state, &whole(&rig, sized(250 * GIB))));
    assert!(matches!(
        too_much,
        PlanRefusal::Refused(Refusal::NoRoom { .. })
    ));
}

#[test]
fn a_clean_linux_data_partition_is_offered_as_home_and_stays_whole() {
    let mut rig = beside_a_data_disk();
    let ctx = rig.context();
    let vdb = disk_of(&scan_of(&ctx, &rig.state), VDB);
    assert!(vdb.partitions[0].can_be_home);
    let options = PlanOptions {
        home: keep_the_data(&rig),
        ..PlanOptions::default()
    };
    let plan = plan_of(&ctx, &rig.state, &whole(&rig, options)).unwrap();
    let home = plan.body.choices.home.unwrap();
    assert_eq!(home.path, VDB);
    let HomeVolume::Kept {
        partuuid: id, fs, ..
    } = home.volume
    else {
        panic!("the partition is kept")
    };
    assert_eq!(id, partuuid(1, 1));
    assert_eq!(fs, HomeFs::Ext4);
}

#[test]
fn a_home_on_a_disk_that_has_files_asks_for_the_word_and_names_what_is_lost() {
    let mut rig = beside_a_data_disk();
    let ctx = rig.context();
    let options = PlanOptions {
        home: HomeChoice::Disk {
            disk: rig.specs[1].id(),
            sequence: rig.specs[1].sequence,
        },
        ..PlanOptions::default()
    };
    let plan = plan_of(&ctx, &rig.state, &whole(&rig, options)).unwrap();
    assert_eq!(plan.body.typed_word, Some(TypedWord::Erase));
    let home = plan.body.choices.home.unwrap();
    assert!(home.erases_a_disk());
    let HomeVolume::WholeDisk { lost, .. } = home.volume else {
        panic!("the disk is erased")
    };
    assert_eq!(lost.len(), 1);
}

#[test]
fn the_disk_smoothie_goes_on_cannot_also_be_the_home_disk() {
    let mut rig = beside_a_data_disk();
    let ctx = rig.context();
    let options = PlanOptions {
        home: HomeChoice::Disk {
            disk: rig.specs[0].id(),
            sequence: rig.specs[0].sequence,
        },
        ..PlanOptions::default()
    };
    let answer = refused(plan_of(&ctx, &rig.state, &whole(&rig, options)));
    assert_eq!(answer, PlanRefusal::NotOffered);
}

#[test]
fn a_partition_can_give_its_place_to_smoothie_and_nothing_else_moves() {
    let mut rig = windows_and_data();
    let ctx = rig.context();
    let plan = plan_of(&ctx, &rig.state, &in_place_of(&rig, 4)).unwrap();
    assert_eq!(plan.body.typed_word, Some(TypedWord::Erase));
    let beside = plan.body.beside.as_ref().unwrap();
    assert_eq!(beside.deleted.len(), 1);
    assert_eq!(beside.deleted[0].partuuid, partuuid(0, 4));
    assert_eq!(beside.kept.len(), 3);
    assert_eq!(plan.body.lost.len(), 1);
    assert!(matches!(beside.boot, BootPlace::WindowsEsp { .. }));
    let first = &plan.body.partitions[0];
    assert_eq!(first.start_bytes, rig.specs[0].parts[3].start);
    assert!(first.number > 4);
    assert!(block_on(rejudge_beside(&ctx, &rig.state, &plan, &chosen(&rig))).is_ok());
}

#[test]
fn deleting_windows_and_its_boot_partition_gives_smoothie_its_own() {
    let mut rig = windows_and_data();
    let ctx = rig.context();
    let request = rig.request(
        0,
        PlanKind::Manual {
            delete: vec![1, 2, 3],
            at_bytes: rig.specs[0].parts[0].start,
        },
    );
    let plan = plan_of(&ctx, &rig.state, &request).unwrap();
    let beside = plan.body.beside.as_ref().unwrap();
    assert_eq!(beside.boot, BootPlace::OwnEsp);
    assert_eq!(beside.kept.len(), 1);
    assert!(!plan.body.choices.starts_windows);
}

#[test]
fn a_partition_that_is_in_use_is_not_deleted() {
    let mut rig = windows_and_data();
    rig.mounted(0, 4, "/mnt");
    let ctx = rig.context();
    let answer = refused(plan_of(&ctx, &rig.state, &in_place_of(&rig, 4)));
    assert!(matches!(answer, PlanRefusal::Refused(_)));
}

#[test]
fn a_partition_too_small_for_smoothie_gets_no_plan() {
    let mut rig = windows_and_data();
    let ctx = rig.context();
    let answer = refused(plan_of(&ctx, &rig.state, &in_place_of(&rig, 2)));
    assert!(matches!(
        answer,
        PlanRefusal::Refused(Refusal::NoRoom { .. })
    ));
}

#[test]
fn a_bitlocker_drive_can_stay_while_another_partition_is_replaced() {
    let mut spec = windows_disk(DISK_MIB, 100 * 1024, false);
    spec.parts[2].blkid = BITLOCKER.to_owned();
    spec.parts.push(part(
        4,
        277 + 100 * 1024,
        80 * 1024,
        LINUX_TYPE,
        "old",
        EXT4,
    ));
    let mut rig = Rig::new(vec![spec]);
    rig.windows_ready();
    rig.ext("/dev/vda4", "clean", "", BLOCKS, FREE_BLOCKS);
    let ctx = rig.context();
    let plan = plan_of(&ctx, &rig.state, &in_place_of(&rig, 4)).unwrap();
    assert_eq!(plan.body.beside.unwrap().kept.len(), 3);
}

#[test]
fn windows_on_another_disk_gets_a_place_in_the_start_menu() {
    let mut windows = windows_disk(DISK_MIB, 100 * 1024, true);
    windows = windows.named(VDB);
    let mut rig = Rig::new(vec![empty_disk(), windows]);
    rig.esp_windows("/dev/vdb1", &partuuid(1, 1), 100 * 1024 * 1024);
    rig.boot_entry(
        1,
        &partuuid(1, 1),
        "Windows Boot Manager",
        r"\EFI\Microsoft\Boot\bootmgfw.efi",
    );
    let ctx = rig.context();
    let plan = plan_of(&ctx, &rig.state, &whole(&rig, PlanOptions::default())).unwrap();
    assert!(plan.body.choices.starts_windows);
}

fn script_delete(rig: &Rig, ctx: &mut Ctx, number: u32) {
    let key = format!("/usr/bin/sfdisk --lock=yes --no-reread --delete {VDA} {number}");
    ctx.runner.reply(&key, 0, "");
    let disks = Arc::clone(&rig.fake_disks);
    ctx.runner.when_run(
        &key,
        Box::new(move || {
            disks.change(VDA, |gpt| {
                gpt.entries.retain(|entry| entry.number != number);
            });
        }),
    );
}

#[test]
fn a_failure_after_deleting_says_the_partition_is_gone() {
    let mut rig = windows_and_data();
    let mut ctx = rig.context();
    let plan = plan_of(&ctx, &rig.state, &in_place_of(&rig, 4)).unwrap();
    ctx.runner.reply("/usr/bin/partx --update /dev/vda", 0, "");
    ctx.runner
        .reply("/usr/bin/udevadm settle --timeout=30", 0, "");
    script_delete(&rig, &mut ctx, 4);
    let dump = "/usr/bin/sfdisk --json /dev/vda";
    ctx.runner.reply(dump, 1, "");
    let mut ledger = DiskLedger::new(InstallKind::Beside);
    let failed = block_on(partition_beside(&ctx, &plan, &chosen(&rig), &mut ledger));
    let error = ledger.told(Step::Partition, failed.unwrap_err());
    let numbers: Vec<u32> = rig
        .fake_disks
        .gpt(VDA)
        .entries
        .iter()
        .map(|entry| entry.number)
        .collect();
    assert_eq!(numbers, [1, 2, 3]);
    let changes = match error.disk_effect {
        DiskEffect::ChangedSafely { changes } => changes,
        other => panic!("the deletion is told, not {other:?}"),
    };
    assert!(changes.contains(&DiskChange::PartitionDeleted {
        partuuid: partuuid(0, 4)
    }));
}

#[test]
fn an_esp_type_partition_is_never_offered_as_home() {
    let mut rig = Rig::new(vec![
        empty_disk(),
        disk(
            VDB,
            100 * 1024,
            vec![part(1, 1, 512, ESP_TYPE, "EFI", VFAT)],
        ),
    ]);
    let ctx = rig.context();
    let vdb = disk_of(&scan_of(&ctx, &rig.state), VDB);
    assert!(!vdb.partitions[0].can_be_home);
}
