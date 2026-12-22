use std::fs::File;
use std::future::Future;
use std::io;
use std::pin::pin;
use std::thread;
use std::time::SystemTime;

use tokio::runtime::Runtime;
use tokio::sync::watch;
use tokio::time;

use crate::firmware::install::before;
use crate::firmware::install::before::Readiness;
use crate::firmware::install::code::Refusal;
use crate::firmware::install::download::DownloadFailure;
use crate::firmware::install::download::ReleaseFile;
use crate::firmware::install::download::SealedRelease;
use crate::firmware::install::ending::Ending;
use crate::firmware::install::fwupd_session::FwupdSession;
use crate::firmware::install::status::Heard;
use crate::firmware::install::status::InstallPhase;
use crate::firmware::install::target::InstallTarget;
use crate::firmware::skipped::FailuresFile;
use crate::job::After;
use crate::job::CancelSwitch;
use crate::job::Progress;
use crate::job::Report;
use crate::job::Run;
use crate::job::Stage;
use crate::job::smoothie_lock;
use crate::job::smoothie_lock::SMOOTHIE_LOCK;
use crate::job::smoothie_lock::WAIT_CHECK_EVERY;

struct FirmwareJob<R: Fn(Report)> {
    run: Run<R>,
    target: InstallTarget,
    asked: watch::Receiver<bool>,
}

pub(crate) fn started(
    target: InstallTarget,
    progress: Progress,
    report: impl Fn(Report) + Send + 'static,
) -> io::Result<CancelSwitch> {
    let (asks, asked) = watch::channel(false);
    thread::Builder::new()
        .name("firmware-job".to_string())
        .spawn(move || {
            let mut job = FirmwareJob {
                run: Run::new(progress, report),
                target,
                asked,
            };
            job.through();
            job.run.report_end(After::RereadFirmware);
        })
        .map(|_| CancelSwitch::for_download(asks))
}

impl<R: Fn(Report)> FirmwareJob<R> {
    fn through(&mut self) {
        let runtime = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime,
            Err(error) => {
                log::warn!("the firmware update can't start: {error}");
                self.ended(Ending::FwupdUnreachable);
                return;
            }
        };
        let Some(_smoothie_lock) = self.smoothie_lock_taken(&runtime) else {
            return;
        };
        let Some(session) = self.session_opened(&runtime) else {
            return;
        };
        let Some(battery_minimum) = self.battery_minimum(&runtime, &session) else {
            return;
        };
        if self.refused_now(battery_minimum) {
            return;
        }
        let Some(release) = self.downloaded(&runtime) else {
            return;
        };
        if !self.still_ready(&runtime, &session, battery_minimum) {
            return;
        }
        self.installed(&runtime, &session, &release);
    }

    fn smoothie_lock_taken(&mut self, runtime: &Runtime) -> Option<File> {
        let lock = match smoothie_lock::opened() {
            Ok(lock) => lock,
            Err(error) => {
                log::warn!("opening {SMOOTHIE_LOCK}: {error}");
                self.run.progress.failed_not_set_up();
                return None;
            }
        };
        loop {
            match smoothie_lock::taken(&lock) {
                Ok(true) => {
                    self.run.progress.enter(Stage::Plan);
                    self.run.show();
                    return Some(lock);
                }
                Ok(false) => {}
                Err(error) => {
                    log::warn!("locking {SMOOTHIE_LOCK}: {error}");
                    self.run.progress.failed_not_set_up();
                    return None;
                }
            }
            self.run.progress.enter(Stage::WaitingLock);
            self.run.show();
            let asked = &mut self.asked;
            let waited = runtime
                .block_on(async { time::timeout(WAIT_CHECK_EVERY, cancel_asked(asked)).await });
            if waited.is_ok() {
                self.run.progress.canceled_before_helper();
                return None;
            }
        }
    }

    fn session_opened(&mut self, runtime: &Runtime) -> Option<FwupdSession> {
        match self.unless_canceled(runtime, FwupdSession::opened())? {
            Ok(session) => Some(session),
            Err(error) => {
                log::warn!("asking fwupd to install {}: {error}", self.target.title);
                self.ended(Ending::FwupdUnreachable);
                None
            }
        }
    }

    fn battery_minimum(&mut self, runtime: &Runtime, session: &FwupdSession) -> Option<i64> {
        self.unless_canceled(runtime, session.battery_threshold())
            .map(before::battery_minimum)
    }

    fn refused_now(&mut self, battery_minimum: i64) -> bool {
        let readiness = Readiness::read();
        let Some(refusal) = readiness.refusal(&self.target, battery_minimum, SystemTime::now())
        else {
            return false;
        };
        self.ended(Ending::Refused(refusal));
        true
    }

    fn downloaded(&mut self, runtime: &Runtime) -> Option<SealedRelease> {
        self.run.progress.enter(Stage::Download);
        self.run.show();
        let release = match ReleaseFile::made() {
            Ok(release) => release,
            Err(error) => {
                log::warn!("downloading {}: {error}", self.target.title);
                self.ended(Ending::DownloadFailed);
                return None;
            }
        };
        log::info!(
            "downloading {} {} ({} from {})",
            self.target.title,
            self.target.version,
            self.target.file_name,
            self.target.remote_id
        );
        let fetched = self.fetched(runtime, &release);
        let ending = match fetched {
            None => {
                self.run.progress.canceled_before_helper();
                return None;
            }
            Some(Err(error)) => {
                let target = &self.target;
                log::warn!("downloading {} {}: {error}", target.title, target.version);
                Ending::DownloadFailed
            }
            Some(Ok(())) => match checked_and_sealed(release, &self.target.sha256) {
                Ok(sealed) => return Some(sealed),
                Err(ending) => ending,
            },
        };
        self.ended(ending);
        None
    }

    fn fetched(
        &mut self,
        runtime: &Runtime,
        release: &ReleaseFile,
    ) -> Option<Result<(), DownloadFailure>> {
        let FirmwareJob { run, target, asked } = self;
        let (bytes_arrived, mut bytes_seen) = watch::channel(0);
        runtime.block_on(async {
            let mut fetching = pin!(release.fetched(target, &bytes_arrived));
            loop {
                tokio::select! {
                    biased;
                    () = cancel_asked(asked) => return None,
                    fetched = &mut fetching => {
                        run.progress.bytes_arrived(*bytes_seen.borrow());
                        run.show();
                        return Some(fetched);
                    }
                    Ok(()) = bytes_seen.changed() => {
                        run.progress.bytes_arrived(*bytes_seen.borrow_and_update());
                        run.show();
                    }
                }
            }
        })
    }

    fn still_ready(
        &mut self,
        runtime: &Runtime,
        session: &FwupdSession,
        battery_minimum: i64,
    ) -> bool {
        if self.refused_now(battery_minimum) {
            return false;
        }
        let FirmwareJob { run, target, asked } = self;
        let offered = session.offered_release(&target.device_id);
        let Some(offered) = answered_unless_canceled(runtime, asked, offered) else {
            run.progress.canceled_before_helper();
            return false;
        };
        let ending = match offered {
            Ok(Some(release)) if target.is_offered_as(&release) => {
                if !*asked.borrow() {
                    return true;
                }
                run.progress.canceled_before_helper();
                return false;
            }
            Ok(_) => Ending::Refused(Refusal::stale()),
            Err(error) => {
                log::warn!("reading {}'s firmware update again: {error}", target.title);
                Ending::FwupdUnreachable
            }
        };
        ending.applied_to(&mut run.progress);
        false
    }

    fn installed(&mut self, runtime: &Runtime, session: &FwupdSession, release: &SealedRelease) {
        let FirmwareJob { run, target, .. } = self;
        run.progress.close_cancel();
        run.progress.enter(Stage::Auth);
        run.show();
        let mut phase = InstallPhase::default();
        let answer = runtime.block_on(session.installed(&target.device_id, release, |heard| {
            phase.heard(heard);
            if !phase.is_installing() {
                return;
            }
            run.progress.enter(Stage::Install);
            if let Heard::Percentage(percent) = heard {
                run.progress.percent_done(percent);
            }
            run.show();
        }));
        let error = match answer {
            Ok(()) => {
                match runtime.block_on(session.restart_now(&target.device_id)) {
                    Ok(Some(after)) => target.restart = target.restart.max(after),
                    Ok(None) => {}
                    Err(error) => {
                        log::info!("reading {} again after its update: {error}", target.title);
                    }
                }
                if let Err(error) =
                    FailuresFile::in_state_folder().record_success(&target.device_id)
                {
                    log::warn!("forgetting the firmware update's earlier failures: {error}");
                }
                run.progress.done_needing(target.restart_word());
                return;
            }
            Err(error) => error,
        };
        log::warn!("installing {} {}: {error}", target.title, target.version);
        let ending = Ending::of_install_error(&error, phase);
        if ending.counts_against_the_release() {
            let recorded =
                FailuresFile::in_state_folder().record_failure(&target.device_id, &target.version);
            if let Err(error) = recorded {
                log::warn!("recording the failed firmware update: {error}");
            }
        }
        ending.applied_to(&mut run.progress);
    }

    fn unless_canceled<T>(
        &mut self,
        runtime: &Runtime,
        asked_of_fwupd: impl Future<Output = T>,
    ) -> Option<T> {
        let answer = answered_unless_canceled(runtime, &mut self.asked, asked_of_fwupd);
        if answer.is_none() {
            self.run.progress.canceled_before_helper();
        }
        answer
    }

    fn ended(&mut self, ending: Ending) {
        ending.applied_to(&mut self.run.progress);
    }
}

fn checked_and_sealed(release: ReleaseFile, sha256: &str) -> Result<SealedRelease, Ending> {
    let mut sealed = release.sealed().map_err(|error| {
        log::warn!("sealing the firmware download: {error}");
        Ending::DownloadFailed
    })?;
    match sealed.matches_checksum(sha256) {
        Ok(true) => Ok(sealed),
        Ok(false) => Err(Ending::DownloadDiffers),
        Err(error) => {
            log::warn!("checking the firmware download: {error}");
            Err(Ending::DownloadFailed)
        }
    }
}

fn answered_unless_canceled<T>(
    runtime: &Runtime,
    asked: &mut watch::Receiver<bool>,
    asked_of_fwupd: impl Future<Output = T>,
) -> Option<T> {
    runtime.block_on(async {
        tokio::select! {
            biased;
            () = cancel_asked(asked) => None,
            answer = asked_of_fwupd => Some(answer),
        }
    })
}

async fn cancel_asked(asked: &mut watch::Receiver<bool>) {
    drop(asked.wait_for(|asked| *asked).await);
}
