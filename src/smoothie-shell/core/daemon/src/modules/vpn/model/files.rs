use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use super::vpn_apps::{self, VpnApp};
use crate::modules::vpn::full_routes;
use crate::util::installed_package;
use crate::util::py;
use crate::util::xdg;

const CURATED_FOLDER: &str = "store/curated";
const IFF_UP: u32 = 0x1;
const IFF_TUN: u32 = 0x1;

#[derive(Clone, Debug)]
pub(in crate::modules::vpn) struct Paths {
    pub net: PathBuf,
    pub index: PathBuf,
    pub ks_mark: PathBuf,
    pub lan_mark: PathBuf,
    pub helper: PathBuf,
    pub state_dir: PathBuf,
    pub root: PathBuf,
    pub curated: PathBuf,
    pub pacman_local: PathBuf,
}

impl Paths {
    pub(in crate::modules::vpn) fn from_env() -> Paths {
        let root = cfg!(debug_assertions)
            .then(|| std::env::var_os("SMOOTHIE_SYSROOT"))
            .flatten()
            .filter(|v| !v.is_empty())
            .map_or_else(|| PathBuf::from("/"), PathBuf::from);
        let state_home = xdg::user_state();
        Paths {
            curated: smoothie_prefix::share().join(CURATED_FOLDER),
            ..Paths::under(&root, &state_home.join("smoothie"))
        }
    }

    pub(in crate::modules::vpn) fn under(root: &Path, state_dir: &Path) -> Paths {
        Paths {
            net: root.join("sys/class/net"),
            index: root.join("var/lib/smoothie-vpn/profiles.json"),
            ks_mark: root.join("run/smoothie-vpn/killswitch"),
            lan_mark: root.join("run/smoothie-vpn/lan"),
            helper: root.join("usr/lib/smoothie/root/vpn-helper"),
            state_dir: state_dir.to_path_buf(),
            root: root.to_path_buf(),
            curated: root.join("usr/share/smoothie").join(CURATED_FOLDER),
            pacman_local: installed_package::local_database(&installed_package::pacman_database(
                root,
            )),
        }
    }

    pub(in crate::modules::vpn) fn state(&self) -> PathBuf {
        self.state_dir.join("vpn.json")
    }

    pub(in crate::modules::vpn) fn places(&self) -> PathBuf {
        self.state_dir.join("vpn-places.json")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::modules::vpn) enum IfaceKind {
    WireGuard,
    Tun,
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::modules::vpn) struct Iface {
    pub name: String,
    pub kind: IfaceKind,
    pub up: bool,
    pub rx_packets: i64,
    pub carries_everything: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::modules::vpn) struct Files {
    pub index: Vec<Value>,
    pub state: Map<String, Value>,
    pub places: Map<String, Value>,
    pub killswitch: Option<String>,
    pub lan_in_effect: bool,
    pub net: Vec<Iface>,
    pub helper: bool,
    pub apps: Vec<VpnApp>,
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

pub(in crate::modules::vpn) fn read(p: &Paths) -> Files {
    let index = match read_json(&p.index) {
        Some(Value::Array(a)) => a,
        _ => Vec::new(),
    };
    let obj = |v: Option<Value>| match v {
        Some(Value::Object(m)) => m,
        _ => Map::new(),
    };
    let killswitch = std::fs::read(&p.ks_mark)
        .ok()
        .map(|b| py::strip(&String::from_utf8_lossy(&b)).to_string())
        .filter(|s| !s.is_empty());
    let mut net = read_net(&p.net);
    let foreign_up =
        |i: &Iface| i.kind != IfaceKind::Other && i.up && !index_names(&index).any(|n| n == i.name);
    if net.iter().any(foreign_up) {
        mark_full_tunnels(&p.net, &mut net);
    }
    Files {
        index,
        state: obj(read_json(&p.state())),
        places: obj(read_json(&p.places())),
        killswitch,
        lan_in_effect: p.lan_mark.exists(),
        net,
        helper: p.helper.exists(),
        apps: vpn_apps::installed(p),
    }
}

pub(super) fn index_names(index: &[Value]) -> impl Iterator<Item = &str> {
    index
        .iter()
        .filter_map(|e| e.get("name").and_then(Value::as_str))
}

fn read_net(net: &Path) -> Vec<Iface> {
    let Ok(entries) = std::fs::read_dir(net) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let dir = net.join(&name);
            let kind = iface_kind(&dir);
            let rx_packets = if kind == IfaceKind::Other {
                0
            } else {
                rx_packets(&dir)
            };
            Iface {
                name,
                kind,
                up: hex_flags(&dir.join("flags")).is_some_and(|f| f & IFF_UP != 0),
                rx_packets,
                carries_everything: false,
            }
        })
        .collect()
}

fn iface_kind(dir: &Path) -> IfaceKind {
    let wireguard = std::fs::read(dir.join("uevent"))
        .is_ok_and(|b| String::from_utf8_lossy(&b).contains("DEVTYPE=wireguard"));
    if wireguard {
        IfaceKind::WireGuard
    } else if hex_flags(&dir.join("tun_flags")).is_some_and(|f| f & IFF_TUN != 0) {
        IfaceKind::Tun
    } else {
        IfaceKind::Other
    }
}

fn hex_flags(path: &Path) -> Option<u32> {
    let text = std::fs::read_to_string(path).ok()?;
    let digits = text.trim().trim_start_matches("0x");
    u32::from_str_radix(digits, 16).ok()
}

fn mark_full_tunnels(net: &Path, ifaces: &mut [Iface]) {
    let carrying = match full_routes::interfaces_carrying_everything() {
        Ok(carrying) => carrying,
        Err(e) => {
            log::warn!("vpn: reading the routes: {e}");
            return;
        }
    };
    for iface in ifaces.iter_mut().filter(|i| i.kind != IfaceKind::Other) {
        let index = std::fs::read_to_string(net.join(&iface.name).join("ifindex"))
            .ok()
            .and_then(|t| t.trim().parse().ok());
        iface.carries_everything = index.is_some_and(|i| carrying.contains(&i));
    }
}

fn rx_packets(dir: &Path) -> i64 {
    let stats = dir.join("statistics");
    let mut out = [0i64; 4];
    for (i, f) in ["rx_bytes", "tx_bytes", "rx_packets", "tx_packets"]
        .iter()
        .enumerate()
    {
        let Some(n) = std::fs::read(stats.join(f))
            .ok()
            .and_then(|b| py::int(&String::from_utf8_lossy(&b)))
        else {
            return 0;
        };
        out[i] = n;
    }
    out[2]
}

pub(super) fn s<'a>(m: &'a Map<String, Value>, k: &str) -> Option<&'a str> {
    m.get(k).and_then(Value::as_str)
}

pub(super) fn strings(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

pub(super) fn str_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

impl Files {
    pub(super) fn state_object(&self, key: &str) -> Option<&Map<String, Value>> {
        self.state.get(key).and_then(Value::as_object)
    }
}
