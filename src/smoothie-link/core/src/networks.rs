use std::fs;
use std::net::IpAddr;
use std::net::Ipv4Addr;
use std::path::Path;

use nix::ifaddrs;
use nix::net::if_::InterfaceFlags;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct LocalNetwork {
    pub(crate) address: Ipv4Addr,
    pub(crate) netmask: Ipv4Addr,
    pub(crate) broadcast: Ipv4Addr,
}

impl LocalNetwork {
    pub(crate) fn contains(&self, address: Ipv4Addr) -> bool {
        let mask = self.netmask.to_bits();
        address.to_bits() & mask == self.address.to_bits() & mask
    }
}

#[must_use]
pub(crate) fn interface_of(address: IpAddr) -> Option<String> {
    let interfaces = ifaddrs::getifaddrs().ok()?;
    interfaces
        .filter(|interface| {
            let held = interface.address.as_ref();
            held.and_then(|held| held.as_sockaddr_in())
                .map(|held| IpAddr::V4(held.ip()))
                .or_else(|| {
                    held.and_then(|held| held.as_sockaddr_in6())
                        .map(|held| IpAddr::V6(held.ip()))
                })
                == Some(address)
        })
        .map(|interface| interface.interface_name)
        .next()
}

#[must_use]
pub(crate) fn on_a_host_only_bridge(address: Ipv4Addr) -> bool {
    interface_of(IpAddr::V4(address))
        .is_some_and(|interface| host_only_bridge(Path::new("/sys/class/net"), &interface))
}

fn host_only_bridge(interfaces: &Path, interface: &str) -> bool {
    let bridge = interfaces.join(interface);
    if !bridge.join("bridge").is_dir() {
        return false;
    }
    let Ok(ports) = fs::read_dir(bridge.join("brif")) else {
        return false;
    };
    ports
        .flatten()
        .all(|port| !interfaces.join(port.file_name()).join("device").exists())
}

#[must_use]
pub(crate) fn local_networks() -> Vec<LocalNetwork> {
    let Ok(interfaces) = ifaddrs::getifaddrs() else {
        return Vec::new();
    };
    let mut networks: Vec<LocalNetwork> = interfaces
        .filter(|interface| {
            interface.flags.contains(InterfaceFlags::IFF_UP)
                && !interface.flags.contains(InterfaceFlags::IFF_LOOPBACK)
        })
        .filter_map(|interface| {
            let address = interface.address?.as_sockaddr_in()?.ip();
            let netmask = interface.netmask?.as_sockaddr_in()?.ip();
            let broadcast = Ipv4Addr::from_bits(address.to_bits() | !netmask.to_bits());
            address.is_private().then_some(LocalNetwork {
                address,
                netmask,
                broadcast,
            })
        })
        .collect();
    networks.sort_by_key(|network| network.address);
    networks.dedup();
    networks
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    struct FakeInterfaces(PathBuf);

    impl FakeInterfaces {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!(
                "smoothie-link-interfaces-{name}-{}",
                std::process::id()
            ));
            fs::remove_dir_all(&root).ok();
            fs::create_dir_all(&root).unwrap();
            Self(root)
        }

        fn real(&self, interface: &str) {
            fs::create_dir_all(self.0.join(interface).join("device")).unwrap();
        }

        fn virtual_one(&self, interface: &str) {
            fs::create_dir_all(self.0.join(interface)).unwrap();
        }

        fn bridge(&self, interface: &str, ports: &[&str]) {
            let bridge = self.0.join(interface);
            fs::create_dir_all(bridge.join("bridge")).unwrap();
            fs::create_dir_all(bridge.join("brif")).unwrap();
            for port in ports {
                fs::create_dir_all(bridge.join("brif").join(port)).unwrap();
            }
        }
    }

    impl Drop for FakeInterfaces {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).ok();
        }
    }

    #[test]
    fn a_bridge_with_only_virtual_ports_or_none_is_host_only() {
        let interfaces = FakeInterfaces::new("host-only");
        interfaces.bridge("docker0", &[]);
        interfaces.virtual_one("veth1");
        interfaces.bridge("virbr0", &["veth1"]);
        assert!(host_only_bridge(&interfaces.0, "docker0"));
        assert!(host_only_bridge(&interfaces.0, "virbr0"));
    }

    #[test]
    fn a_bridge_with_a_real_port_and_every_plain_interface_are_kept() {
        let interfaces = FakeInterfaces::new("kept");
        interfaces.real("eth0");
        interfaces.virtual_one("tap0");
        interfaces.bridge("br0", &["tap0", "eth0"]);
        interfaces.real("wlan0");
        interfaces.virtual_one("wg0");
        assert!(!host_only_bridge(&interfaces.0, "br0"));
        assert!(!host_only_bridge(&interfaces.0, "wlan0"));
        assert!(!host_only_bridge(&interfaces.0, "wg0"));
        assert!(!host_only_bridge(&interfaces.0, "gone0"));
    }
}
