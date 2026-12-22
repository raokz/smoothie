use serde_json::{Value, json};

use crate::util::desktop;

use super::files::{Files, IfaceKind, index_names};
use super::vpn_apps::VpnApp;

const ANOTHER_VPN: &str = "another VPN";

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::modules::vpn) struct AppTunnel<'files> {
    pub interface: &'files str,
    pub app: Option<&'files VpnApp>,
}

impl AppTunnel<'_> {
    pub(in crate::modules::vpn) fn title(&self) -> &str {
        self.app.map_or(ANOTHER_VPN, |a| a.name.as_str())
    }

    pub(in crate::modules::vpn) fn to_json(self) -> Value {
        json!({
            "name": self.title(),
            "interface": self.interface,
            "package": self.app.map(|a| a.package.as_str()),
            "desktop": self.app.and_then(|a| a.desktop.as_deref()),
        })
    }
}

impl Files {
    pub(in crate::modules::vpn) fn app_tunnel(&self) -> Option<AppTunnel<'_>> {
        let iface = self.net.iter().find(|i| {
            i.kind != IfaceKind::Other
                && i.up
                && i.carries_everything
                && !index_names(&self.index).any(|n| n == i.name)
        })?;
        Some(AppTunnel {
            interface: &iface.name,
            app: self
                .apps
                .iter()
                .find(|a| a.interfaces.contains(&iface.name)),
        })
    }

    pub(in crate::modules::vpn) fn app_rows(&self) -> Vec<Value> {
        let connected = self
            .app_tunnel()
            .and_then(|t| t.app)
            .map(|a| a.package.as_str());
        let index = desktop::installed_apps();
        self.apps
            .iter()
            .map(|app| {
                let entry = app.desktop.as_deref().and_then(|id| index.entry(id));
                json!({
                    "id": app.package,
                    "title": app.name,
                    "icon": entry.and_then(|e| e.icon.as_deref()),
                    "desktop": entry.map(|e| e.id.as_str()),
                    "connected": connected == Some(app.package.as_str()),
                })
            })
            .collect()
    }
}
