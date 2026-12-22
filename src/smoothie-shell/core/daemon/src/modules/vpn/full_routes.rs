use std::collections::HashMap;
use std::collections::HashSet;
use std::io;

use rustix::io::Errno;
use rustix::net::{self, AddressFamily, RecvFlags, SendFlags, SocketType, netlink};

const RTM_NEWROUTE: u16 = 24;
const RTM_GETROUTE: u16 = 26;
const NLMSG_ERROR: u16 = 2;
const NLMSG_DONE: u16 = 3;
const NLM_F_REQUEST: u16 = 0x1;
const NLM_F_DUMP: u16 = 0x300;
const RTN_UNICAST: u8 = 1;
const RTA_DST: u16 = 1;
const RTA_OIF: u16 = 4;
const HEADER_BYTES: usize = 16;
const ROUTE_MESSAGE_BYTES: usize = 12;
const ATTRIBUTE_HEADER_BYTES: usize = 4;
const RECEIVE_BUFFER_BYTES: usize = 32768;

const AF_INET6: u8 = 10;
const MOST_OF_THE_SPACE: f64 = 0.5;

#[derive(Default)]
struct Routes {
    spans: HashMap<(u32, bool), Vec<(u128, u128)>>,
}

impl Routes {
    fn add(&mut self, v6: bool, prefix_bits: u8, destination: &[u8], interface: u32) {
        let width: u32 = if v6 { 128 } else { 32 };
        let mut bytes = [0u8; 16];
        let given = destination
            .len()
            .min(usize::try_from(width / 8).unwrap_or(16));
        bytes[..given].copy_from_slice(&destination[..given]);
        let address = u128::from_be_bytes(bytes) >> (128 - width);
        let host_bits = width - u32::from(prefix_bits).min(width);
        let mask = if host_bits == 0 {
            0
        } else {
            u128::MAX >> (128 - host_bits)
        };
        let start = address & !mask;
        self.spans
            .entry((interface, v6))
            .or_default()
            .push((start, start | mask));
    }

    fn carrying_everything(self) -> HashSet<u32> {
        self.spans
            .into_iter()
            .filter_map(|((interface, v6), spans)| {
                (covered(spans) >= MOST_OF_THE_SPACE * space(v6)).then_some(interface)
            })
            .collect()
    }
}

fn space(v6: bool) -> f64 {
    if v6 { 2f64.powi(128) } else { 2f64.powi(32) }
}

fn covered(mut spans: Vec<(u128, u128)>) -> f64 {
    spans.sort_unstable();
    let mut total = 0.0;
    let mut current: Option<(u128, u128)> = None;
    for (start, end) in spans {
        current = match current {
            Some((s, e)) if start <= e.saturating_add(1) => Some((s, e.max(end))),
            Some((s, e)) => {
                total += size(s, e);
                Some((start, end))
            }
            None => Some((start, end)),
        };
    }
    total + current.map_or(0.0, |(s, e)| size(s, e))
}

fn size(start: u128, end: u128) -> f64 {
    (end - start) as f64 + 1.0
}

pub(super) fn interfaces_carrying_everything() -> io::Result<HashSet<u32>> {
    let socket = net::socket_with(
        AddressFamily::NETLINK,
        SocketType::RAW,
        net::SocketFlags::CLOEXEC,
        None,
    )?;
    net::bind(&socket, &netlink::SocketAddrNetlink::new(0, 0))?;
    let mut routes = Routes::default();
    for family in [AddressFamily::INET, AddressFamily::INET6] {
        net::send(&socket, &dump_request(family), SendFlags::empty())?;
        read_dump(&socket, &mut routes)?;
    }
    Ok(routes.carrying_everything())
}

fn dump_request(family: AddressFamily) -> Vec<u8> {
    let length = HEADER_BYTES + ROUTE_MESSAGE_BYTES;
    let mut request = Vec::with_capacity(length);
    let declared = u32::try_from(length).expect("a route request is a few bytes long");
    request.extend_from_slice(&declared.to_ne_bytes());
    request.extend_from_slice(&RTM_GETROUTE.to_ne_bytes());
    request.extend_from_slice(&(NLM_F_REQUEST | NLM_F_DUMP).to_ne_bytes());
    request.extend_from_slice(&[0; 8]);
    request.push(u8::try_from(family.as_raw()).expect("INET and INET6 fit in a byte"));
    request.resize(length, 0);
    request
}

fn read_dump(socket: &impl std::os::fd::AsFd, routes: &mut Routes) -> io::Result<()> {
    let mut buffer = vec![0u8; RECEIVE_BUFFER_BYTES];
    loop {
        let received = match net::recv(socket, &mut buffer[..], RecvFlags::empty()) {
            Ok((received, _)) => received,
            Err(Errno::INTR) => continue,
            Err(e) => return Err(e.into()),
        };
        if read_messages(&buffer[..received], routes)? {
            return Ok(());
        }
    }
}

fn read_messages(mut bytes: &[u8], routes: &mut Routes) -> io::Result<bool> {
    while bytes.len() >= HEADER_BYTES {
        let length = usize::try_from(u32_at(bytes, 0)).unwrap_or(usize::MAX);
        if length < HEADER_BYTES || length > bytes.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "short netlink message",
            ));
        }
        match u16_at(bytes, 4) {
            NLMSG_DONE => return Ok(true),
            NLMSG_ERROR => return Err(io::Error::other("the kernel refused the route dump")),
            RTM_NEWROUTE => read_route(&bytes[HEADER_BYTES..length], routes),
            _ => {}
        }
        bytes = &bytes[aligned(length).min(bytes.len())..];
    }
    Ok(false)
}

fn read_route(message: &[u8], routes: &mut Routes) {
    if message.len() < ROUTE_MESSAGE_BYTES || message[7] != RTN_UNICAST {
        return;
    }
    let v6 = message[0] == AF_INET6;
    let prefix_bits = message[1];
    let mut destination: &[u8] = &[];
    let mut interface = None;
    let mut attributes = &message[ROUTE_MESSAGE_BYTES..];
    while attributes.len() >= ATTRIBUTE_HEADER_BYTES {
        let length = usize::from(u16_at(attributes, 0));
        if length < ATTRIBUTE_HEADER_BYTES || length > attributes.len() {
            return;
        }
        let value = &attributes[ATTRIBUTE_HEADER_BYTES..length];
        match u16_at(attributes, 2) {
            RTA_DST => destination = value,
            RTA_OIF if value.len() >= 4 => interface = Some(u32_at(value, 0)),
            _ => {}
        }
        attributes = &attributes[aligned(length).min(attributes.len())..];
    }
    if let Some(interface) = interface {
        routes.add(v6, prefix_bits, destination, interface);
    }
}

fn aligned(length: usize) -> usize {
    length.div_ceil(4) * 4
}

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_ne_bytes([bytes[at], bytes[at + 1]])
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_ne_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_default_route_or_both_halves_carry_everything_one_half_does_not() {
        let mut routes = Routes::default();
        routes.add(false, 0, &[], 3);
        routes.add(false, 1, &[0], 7);
        routes.add(false, 1, &[128], 7);
        routes.add(false, 2, &[0], 9);
        routes.add(false, 24, &[192, 168, 1, 0], 11);
        let carrying = routes.carrying_everything();
        assert_eq!(carrying, HashSet::from([3, 7]));
    }

    #[test]
    fn many_routes_around_the_private_ranges_carry_everything() {
        let mut routes = Routes::default();
        for (prefix, first) in [
            (5, 0u8),
            (7, 8),
            (8, 11),
            (6, 12),
            (4, 16),
            (3, 32),
            (2, 64),
            (1, 128),
        ] {
            routes.add(false, prefix, &[first], 4);
        }
        routes.add(false, 8, &[10], 5);
        routes.add(false, 12, &[172, 16], 5);
        assert_eq!(routes.carrying_everything(), HashSet::from([4]));
    }

    #[test]
    fn the_same_routes_in_two_tables_count_once() {
        let mut routes = Routes::default();
        routes.add(false, 2, &[0], 6);
        routes.add(false, 2, &[0], 6);
        routes.add(true, 3, &[0x20], 8);
        routes.add(true, 3, &[0x20], 8);
        assert!(routes.carrying_everything().is_empty());
    }

    #[test]
    fn an_ipv6_default_route_carries_everything() {
        let mut routes = Routes::default();
        routes.add(true, 0, &[], 12);
        assert_eq!(routes.carrying_everything(), HashSet::from([12]));
    }

    #[test]
    fn the_kernel_answers_a_route_dump() {
        assert!(interfaces_carrying_everything().is_ok());
    }
}
