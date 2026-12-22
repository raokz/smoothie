use std::sync::Arc;

use smoothie_efi::Guid;
use smoothie_efi::VariableName;
use smoothie_install_proto::HomeChoice;
use smoothie_install_proto::Plan;
use smoothie_install_proto::PlanKind;
use smoothie_install_proto::Refusal;

use super::BesideState;
use super::ChosenDisk;
use super::FreshPlanError;
use super::PlanError;
use super::beside_gates::options_for;
use super::beside_plan::plan_beside;
use super::choices::Reading;
use super::choices::can_be_home;
use super::choices::settle;
use super::choices::starts_windows_unasked;
use super::digest_of;
use super::fresh::whole_disk_now;
use crate::devices::Devices;
use crate::runner::Runner;
use crate::scan;
use crate::scan::DiskSurvey;
use crate::scan::Scan;
use crate::scan::ScanError;
use crate::scan::ScannedDisk;
use crate::scan::Survey;
use crate::scan::SurveyInputs;
use crate::state::PlanRefusal;
use crate::state::PlanRequest;
use crate::steps::StepContext;
use crate::steps::preflight::nvram_writes_work;
use crate::steps::preflight::snapshot_now;

const SYSTEMD_VENDOR: &str = "8cf2644b-4b0b-428f-9387-6d876050dc67";
const HIBERNATE_LOCATION: &str = "HibernateLocation";

pub(crate) async fn nvram_writable<R: Runner, D: Devices>(
    ctx: &StepContext<R, D>,
    state: &BesideState,
) -> bool {
    if let Some(known) = state.nvram_known() {
        return known;
    }
    let store = Arc::clone(&ctx.efivars);
    let tested = tokio::task::spawn_blocking(move || nvram_writes_work(&*store).is_ok())
        .await
        .unwrap_or(false);
    state.nvram_learned(tested)
}

async fn hibernate_location_set<R: Runner, D: Devices>(ctx: &StepContext<R, D>) -> bool {
    let Ok(vendor) = SYSTEMD_VENDOR.parse::<Guid>() else {
        return true;
    };
    let name = VariableName {
        name: HIBERNATE_LOCATION.to_owned(),
        vendor,
    };
    let store = Arc::clone(&ctx.efivars);
    tokio::task::spawn_blocking(move || store.read(&name))
        .await
        .map_or(true, |read| !matches!(read, Ok(None)))
}

pub(crate) async fn scan_and_survey<R: Runner, D: Devices>(
    ctx: &StepContext<R, D>,
    state: &BesideState,
) -> Result<(Scan, Survey), ScanError> {
    let (scan, beside) = scan::scan_for_beside(&ctx.runner, &ctx.devices, &ctx.system).await?;
    let snapshot = snapshot_now(&ctx.efivars).await.ok();
    let inputs = SurveyInputs {
        snapshot: snapshot.as_ref(),
        nvram_ok: snapshot.is_some() && nvram_writable(ctx, state).await,
        hibernate_location_set: hibernate_location_set(ctx).await,
        disks: &ctx.disks,
        power_supplies: &ctx.system.power_supplies,
        work_dir: &ctx.work_dir,
        system: &ctx.system,
        beside: &beside,
    };
    let survey = scan::survey_machine(&ctx.runner, &scan, &inputs).await?;
    Ok((scan, survey))
}

pub async fn scan_machine<R: Runner, D: Devices>(
    ctx: &StepContext<R, D>,
    state: &BesideState,
) -> Result<Scan, ScanError> {
    Ok(scan_filled(ctx, state).await?.0)
}

pub(crate) async fn scan_filled<R: Runner, D: Devices>(
    ctx: &StepContext<R, D>,
    state: &BesideState,
) -> Result<(Scan, Survey), ScanError> {
    let (mut scan, survey) = scan_and_survey(ctx, state).await?;
    for (disk, surveyed) in scan.disks.iter_mut().zip(&survey.disks) {
        let options = options_for(disk, surveyed, &survey, state);
        disk.view.beside = options;
        name_partitions(disk, surveyed);
        let homes: Vec<u32> = surveyed
            .parts
            .iter()
            .filter(|part| can_be_home(disk, surveyed, &survey, part))
            .map(|part| part.number)
            .collect();
        for partition in &mut disk.view.partitions {
            partition.can_be_home = partition
                .number
                .is_some_and(|number| homes.contains(&number));
        }
    }
    Ok((scan, survey))
}

fn name_partitions(disk: &mut ScannedDisk, surveyed: &DiskSurvey) {
    for (number, system) in &surveyed.neighbours {
        if let Some(partition) = disk
            .view
            .partitions
            .iter_mut()
            .find(|partition| partition.number == Some(*number))
        {
            partition.system = Some(system.clone());
        }
    }
}

pub async fn plan_now<R: Runner, D: Devices>(
    ctx: &StepContext<R, D>,
    state: &BesideState,
    request: &PlanRequest,
) -> Result<Plan, PlanRefusal> {
    if request.kind == PlanKind::Whole {
        let chosen = ChosenDisk {
            id: request.disk.clone(),
            sequence: request.sequence,
        };
        return plan_whole(ctx, state, request, &chosen).await;
    }
    let (scan, survey) = scan_filled(ctx, state)
        .await
        .map_err(|_| PlanRefusal::CantRead)?;
    let (index, disk) = scan
        .find_again(&request.disk, request.sequence, None)
        .ok_or(PlanRefusal::DiskGone)?;
    let surveyed = &survey.disks[index];
    let reading = (disk.clone(), ctx.system.clone(), Arc::clone(&ctx.disks));
    let fingerprint =
        tokio::task::spawn_blocking(move || reading.2.fingerprint(&reading.0, &reading.1))
            .await
            .map_err(|_| PlanRefusal::CantRead)?
            .map_err(|_| PlanRefusal::DiskChanged)?;
    let mut body = plan_beside(
        disk,
        surveyed,
        &survey,
        state,
        &fingerprint,
        (&request.kind, request.encrypt, request.options.root_bytes),
    )?
    .body;
    let reading = Reading {
        scan: &scan,
        survey: &survey,
        disks: Arc::clone(&ctx.disks),
        system: ctx.system.clone(),
    };
    settle(&mut body, &request.options, &reading).await?;
    let digest = digest_of(&body, &fingerprint);
    Ok(Plan { body, digest })
}

async fn plan_whole<R: Runner, D: Devices>(
    ctx: &StepContext<R, D>,
    state: &BesideState,
    request: &PlanRequest,
    chosen: &ChosenDisk,
) -> Result<Plan, PlanRefusal> {
    let scan = scan::scan(&ctx.runner, &ctx.devices, &ctx.system)
        .await
        .map_err(|_| PlanRefusal::CantRead)?;
    let have_bytes = scan
        .find_again(&chosen.id, chosen.sequence, None)
        .map_or(0, |(_, disk)| disk.view.size_bytes);
    let fresh = whole_disk_now(
        scan,
        Arc::clone(&ctx.disks),
        &ctx.system,
        chosen,
        (request.encrypt, request.options.root_bytes),
    )
    .await
    .map_err(|error| whole_refusal(error, request.options.root_bytes, have_bytes))?;
    let mut body = fresh.plan.body;
    let asks_about_other_disks =
        request.options.home != HomeChoice::Inside || starts_windows_unasked(&body, &fresh.scan);
    let (scan, survey) = if asks_about_other_disks {
        scan_filled(ctx, state)
            .await
            .map_err(|_| PlanRefusal::CantRead)?
    } else {
        (fresh.scan, Survey::nothing())
    };
    let reading = Reading {
        scan: &scan,
        survey: &survey,
        disks: Arc::clone(&ctx.disks),
        system: ctx.system.clone(),
    };
    settle(&mut body, &request.options, &reading).await?;
    let digest = digest_of(&body, &fresh.fingerprint);
    Ok(Plan { body, digest })
}

fn whole_refusal(error: FreshPlanError, wanted_bytes: Option<u64>, have_bytes: u64) -> PlanRefusal {
    match error {
        FreshPlanError::DiskGone(_) => PlanRefusal::DiskGone,
        FreshPlanError::Plan(PlanError::Refused(why)) => PlanRefusal::Refused(why),
        FreshPlanError::Plan(PlanError::NoRoom) => PlanRefusal::Refused(Refusal::NoRoom {
            need_bytes: wanted_bytes.unwrap_or(have_bytes),
            have_bytes,
        }),
        FreshPlanError::Plan(_) | FreshPlanError::Fingerprint(_) => PlanRefusal::DiskChanged,
        FreshPlanError::Scan(_) | FreshPlanError::Interrupted => PlanRefusal::CantRead,
    }
}
