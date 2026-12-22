use serde::Deserialize;
use serde_json::{Value, json};

use crate::mailbox::CmdError;

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub(super) struct OfferedWindow {
    pub handle: u32,
    pub address: String,
    #[serde(default)]
    pub class: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub(super) struct Offer {
    #[serde(default)]
    pub windows: Vec<OfferedWindow>,
    #[serde(default)]
    pub screens: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Size {
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Target {
    Screen(String),
    Window(u32),
    Region {
        screen: String,
        x: u32,
        y: u32,
        width: u32,
        height: u32,
    },
}

impl Offer {
    #[must_use]
    pub(super) fn window_at(&self, address: &str) -> Option<&OfferedWindow> {
        self.windows
            .iter()
            .find(|window| window.address.eq_ignore_ascii_case(address))
    }

    pub(super) fn chosen(
        &self,
        target: &Value,
        size_of: impl Fn(&str) -> Option<Size>,
    ) -> Result<Target, CmdError> {
        match target["kind"].as_str() {
            Some("screen") => Ok(Target::Screen(self.offered_screen(target)?.to_string())),
            Some("window") => {
                let handle = target["handle"]
                    .as_u64()
                    .and_then(|h| u32::try_from(h).ok());
                handle
                    .filter(|handle| self.windows.iter().any(|w| w.handle == *handle))
                    .map(Target::Window)
                    .ok_or_else(|| CmdError::bad_request("handle: a window offered".into()))
            }
            Some("region") => {
                let screen = self.offered_screen(target)?;
                let size = size_of(screen)
                    .ok_or_else(|| CmdError::not_found(format!("no screen {screen} now")))?;
                region_on(screen, size, target)
            }
            _ => Err(CmdError::bad_request(
                "target.kind: screen, window or region".into(),
            )),
        }
    }

    fn offered_screen<'offer>(&'offer self, target: &Value) -> Result<&'offer str, CmdError> {
        let name = target["output"].as_str().unwrap_or_default();
        self.screens
            .iter()
            .find(|screen| *screen == name)
            .map(String::as_str)
            .ok_or_else(|| CmdError::bad_request("output: a screen offered".into()))
    }
}

fn region_on(screen: &str, size: Size, target: &Value) -> Result<Target, CmdError> {
    let edge = |key: &str| target[key].as_f64().filter(|value| value.is_finite());
    let (Some(left), Some(top), Some(width), Some(height)) =
        (edge("x"), edge("y"), edge("w"), edge("h"))
    else {
        return Err(CmdError::bad_request(
            "x, y, w, h: the area in points".into(),
        ));
    };
    let screen_width = f64::from(size.width);
    let screen_height = f64::from(size.height);
    let right = (left + width.max(0.0)).clamp(0.0, screen_width).round();
    let bottom = (top + height.max(0.0)).clamp(0.0, screen_height).round();
    let left = left.clamp(0.0, screen_width).round();
    let top = top.clamp(0.0, screen_height).round();
    let (width, height) = (whole_points(right - left), whole_points(bottom - top));
    if width == 0 || height == 0 {
        return Err(CmdError::bad_request("the area has no size".into()));
    }
    Ok(Target::Region {
        screen: screen.to_string(),
        x: whole_points(left),
        y: whole_points(top),
        width,
        height,
    })
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "rounded and kept within the screen's size first"
)]
fn whole_points(value: f64) -> u32 {
    value as u32
}

impl Target {
    #[must_use]
    pub(super) fn to_json(&self) -> Value {
        match self {
            Target::Screen(screen) => json!({"kind": "screen", "output": screen}),
            Target::Window(handle) => json!({"kind": "window", "handle": handle}),
            Target::Region {
                screen,
                x,
                y,
                width,
                height,
            } => json!({"kind": "region", "output": screen, "x": x, "y": y,
                        "w": width, "h": height}),
        }
    }
}
