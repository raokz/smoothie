use std::io::Read;
use std::io::Write;
use std::os::unix::net::UnixListener;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::mpsc;
use std::sync::mpsc::Receiver;
use std::sync::mpsc::Sender;
use std::thread;
use std::thread::JoinHandle;

const HEADER_BYTES: usize = 8;
const WORD_BYTES: usize = 4;

pub const DISPLAY: u32 = 1;
pub const REGISTRY: u32 = 2;
const SYNC_CALLBACK: u32 = 3;
pub const FIRST_BOUND: u32 = 4;

pub struct Request {
    pub object: u32,
    pub opcode: u16,
    pub args: Vec<u8>,
}

fn message(object: u32, opcode: u16, args: &[u8]) -> Vec<u8> {
    let size = u32::try_from(HEADER_BYTES + args.len()).unwrap();
    let mut bytes = object.to_ne_bytes().to_vec();
    bytes.extend_from_slice(&((size << 16) | u32::from(opcode)).to_ne_bytes());
    bytes.extend_from_slice(args);
    bytes
}

fn string(text: &str) -> Vec<u8> {
    let mut bytes = u32::try_from(text.len() + 1)
        .unwrap()
        .to_ne_bytes()
        .to_vec();
    bytes.extend_from_slice(text.as_bytes());
    bytes.push(0);
    bytes.resize(bytes.len().next_multiple_of(WORD_BYTES), 0);
    bytes
}

fn global(name: u32, interface: &str, version: u32) -> Vec<u8> {
    let mut args = name.to_ne_bytes().to_vec();
    args.extend(string(interface));
    args.extend_from_slice(&version.to_ne_bytes());
    message(REGISTRY, 0, &args)
}

#[must_use]
pub fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_ne_bytes(bytes[at..at + WORD_BYTES].try_into().unwrap())
}

fn requests(stream: &mut UnixStream, count: usize) -> Vec<Request> {
    let mut found = Vec::new();
    let mut received = Vec::new();
    while found.len() < count {
        let mut chunk = [0u8; 1024];
        let read = stream.read(&mut chunk).unwrap();
        assert!(read > 0, "core hung up");
        received.extend_from_slice(&chunk[..read]);
        while received.len() >= HEADER_BYTES {
            let size = (word(&received, WORD_BYTES) >> 16) as usize;
            if received.len() < size {
                break;
            }
            let bytes: Vec<u8> = received.drain(..size).collect();
            found.push(Request {
                object: word(&bytes, 0),
                opcode: u16::try_from(word(&bytes, WORD_BYTES) & 0xffff).unwrap(),
                args: bytes[HEADER_BYTES..].to_vec(),
            });
        }
    }
    found
}

pub struct Compositor {
    events: Sender<(u32, u16)>,
    pub asked: Receiver<Vec<Request>>,
    serving: JoinHandle<()>,
}

impl Compositor {
    #[must_use]
    pub fn serve(
        socket: &Path,
        globals: &'static [(u32, &'static str, u32)],
        requests_after_globals: usize,
    ) -> Compositor {
        let listener = UnixListener::bind(socket).unwrap();
        let (events, to_send) = mpsc::channel();
        let (tell_asked, asked) = mpsc::channel();
        let serving = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut seen = requests(&mut stream, 2);
            let mut offered = Vec::new();
            for (name, interface, version) in globals {
                offered.extend(global(*name, interface, *version));
            }
            offered.extend(message(SYNC_CALLBACK, 0, &0u32.to_ne_bytes()));
            stream.write_all(&offered).unwrap();
            seen.extend(requests(&mut stream, requests_after_globals));
            tell_asked.send(seen).unwrap();
            while let Ok((object, opcode)) = to_send.recv() {
                stream.write_all(&message(object, opcode, &[])).unwrap();
            }
        });
        Compositor {
            events,
            asked,
            serving,
        }
    }

    pub fn send(&self, object: u32, opcode: u16) {
        self.events.send((object, opcode)).unwrap();
    }

    pub fn stop(self) {
        drop(self.events);
        self.serving.join().unwrap();
    }
}
