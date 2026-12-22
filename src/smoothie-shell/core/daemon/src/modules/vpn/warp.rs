use tokio::task;

use super::error::VpnError;
use super::model::{self, Paths, Profile, WARP_NAME};
use super::root_helper;
use super::warp_sign_up;

pub(super) async fn added(paths: &Paths) -> Result<String, VpnError> {
    let profiles = model::read(paths).profiles();
    if let Some(warp) = model::warp_profile(&profiles) {
        return Ok(warp.key());
    }
    root_helper::installed(paths)?;
    let profile = warp_sign_up::new_profile().await?;
    let name = free_name(&profiles);
    let key = format!("server/{name}");
    let paths = paths.clone();
    task::spawn_blocking(move || {
        root_helper::run(
            &paths,
            &["import", name.as_str()],
            profile.as_bytes(),
            root_helper::ADDING_FAILED,
        )
    })
    .await??;
    Ok(key)
}

fn free_name(profiles: &[Profile]) -> String {
    let taken = |name: &str| profiles.iter().any(|p| p.name == name);
    std::iter::once(WARP_NAME.to_string())
        .chain((2..=profiles.len() + 1).map(|n| format!("{WARP_NAME}-{n}")))
        .find(|name| !taken(name))
        .expect("more names than servers")
}
