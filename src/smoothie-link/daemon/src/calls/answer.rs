use std::time::Duration;

use tokio::time;
use zbus::Connection;
use zbus::MessageStream;

use super::hands_free::Failure;
use super::lines::Found;
use super::transport;
use super::transport::Answered;
use super::transport::Sound;

const SOUND_WAIT: Duration = Duration::from_secs(4);
const ANSWER_SETTLE: Duration = Duration::from_secs(1);

pub(super) async fn answer(bus: &Connection, found: &Found) -> Result<(), Failure> {
    if found.waiting {
        return Err(Failure::OnPhone);
    }
    let gateway = found.gateway.as_str();
    let mut states = watched(bus, gateway).await?;
    sound_allowed(bus, gateway).await?;
    match transport::answer(bus, &found.call).await {
        Answered::Yes => {}
        Answered::NotRinging => still_live(bus, &found.call).await?,
        Answered::Unknown(error) => {
            log::warn!("{error}");
            time::sleep(ANSWER_SETTLE).await;
            match transport::call_state(bus, &found.call).await.as_deref() {
                Some("active") => {}
                None | Some("disconnected") => return Err(Failure::Gone),
                Some(_) => return Err(Failure::Unreachable),
            }
        }
    }
    sound(bus, &mut states, gateway).await
}

pub(super) async fn sound_here(bus: &Connection, found: &Found) -> Result<(), Failure> {
    let gateway = found.gateway.as_str();
    let mut states = watched(bus, gateway).await?;
    sound_allowed(bus, gateway).await?;
    sound(bus, &mut states, gateway).await
}

async fn sound(bus: &Connection, states: &mut MessageStream, gateway: &str) -> Result<(), Failure> {
    let arrived = transport::sound_arrives(bus, states, gateway, SOUND_WAIT, Sound::Active).await;
    if arrived == Sound::Active {
        return Ok(());
    }
    log::info!("the call is answered but the phone sent no call sound; asking it for the sound");
    if let Err(error) = transport::activate(bus, gateway).await {
        log::warn!("{error}");
    }
    match transport::sound_arrives(bus, states, gateway, SOUND_WAIT, Sound::Active).await {
        Sound::Active => Ok(()),
        _ => Err(Failure::SoundStayed),
    }
}

async fn watched(bus: &Connection, gateway: &str) -> Result<MessageStream, Failure> {
    transport::states(bus, gateway).await.map_err(|error| {
        log::warn!("the call sound can't be watched: {error}");
        Failure::Unreachable
    })
}

async fn still_live(bus: &Connection, call: &str) -> Result<(), Failure> {
    match transport::call_state(bus, call).await.as_deref() {
        None | Some("disconnected") => Err(Failure::Gone),
        Some(_) => Ok(()),
    }
}

async fn sound_allowed(bus: &Connection, gateway: &str) -> Result<(), Failure> {
    if let Err(error) = transport::set_reject(bus, gateway, false).await {
        log::warn!("{error}");
        return Err(Failure::Unreachable);
    }
    if transport::rejects_sound(bus, gateway).await != Some(false) {
        log::warn!("the call sound is still refused, so the call is not answered here");
        return Err(Failure::Unreachable);
    }
    Ok(())
}
