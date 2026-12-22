use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    Camera,
    Microphone,
    Screen,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub(super) struct Page {
    #[serde(default)]
    pub site: Option<String>,
    #[serde(default)]
    pub tab: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub camera: bool,
    #[serde(default)]
    pub microphone: bool,
    #[serde(default)]
    pub screen: bool,
}

impl Page {
    #[must_use]
    pub(super) fn uses(&self, device: Device) -> bool {
        match device {
            Device::Camera => self.camera,
            Device::Microphone => self.microphone,
            Device::Screen => self.screen,
        }
    }
}

#[derive(Deserialize)]
pub(super) struct Sharing {
    pub sharing: Vec<Page>,
}
