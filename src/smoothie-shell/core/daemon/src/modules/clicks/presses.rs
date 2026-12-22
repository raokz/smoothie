use std::io;
use std::os::fd::AsFd;
use std::os::fd::BorrowedFd;
use std::os::fd::OwnedFd;
use std::path::Path;
use std::path::PathBuf;

use rustix::fs::inotify;
use rustix::io::Errno;
use rustix::net::AddressFamily;
use rustix::net::RecvFlags;
use rustix::net::SocketAddrUnix;
use rustix::net::SocketFlags;
use rustix::net::SocketType;

use crate::modules::hypr::socket;

const PLUGIN_SOCKET: &str = ".clicks.sock";
const STRIKE_BYTES: usize = 4;
const FOLDER_EVENTS_BYTES: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Input {
    Key,
    Space,
    Enter,
    Backspace,
    Button,
    RightButton,
}

impl Input {
    fn from_wire(kind: u8) -> Option<Input> {
        match kind {
            0 => Some(Input::Key),
            1 => Some(Input::Space),
            2 => Some(Input::Enter),
            3 => Some(Input::Backspace),
            4 => Some(Input::Button),
            5 => Some(Input::RightButton),
            _ => None,
        }
    }

    #[must_use]
    pub(super) fn is_button(self) -> bool {
        matches!(self, Input::Button | Input::RightButton)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Motion {
    Down,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Press {
    pub input: Input,
    pub motion: Motion,
    pub pair: u16,
}

impl Press {
    fn from_wire(strike: [u8; STRIKE_BYTES]) -> Option<Press> {
        let [kind, motion, pair @ ..] = strike;
        Some(Press {
            input: Input::from_wire(kind)?,
            motion: match motion {
                0 => Motion::Down,
                1 => Motion::Up,
                _ => return None,
            },
            pair: u16::from_ne_bytes(pair),
        })
    }
}

#[derive(Debug)]
enum Source {
    Plugin(OwnedFd),
    FolderUntilThePluginIsThere(OwnedFd),
}

impl Source {
    fn find(socket: &Path) -> io::Result<Source> {
        let folder = inotify::init(inotify::CreateFlags::CLOEXEC | inotify::CreateFlags::NONBLOCK)?;
        let parent = socket
            .parent()
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        inotify::add_watch(&folder, parent, inotify::WatchFlags::MOVED_TO)?;
        match connected(socket) {
            Ok(plugin) => Ok(Source::Plugin(plugin)),
            Err(error) => {
                log::debug!("clicks: {}: {error}; waiting for it", socket.display());
                Ok(Source::FolderUntilThePluginIsThere(folder))
            }
        }
    }
}

fn connected(socket: &Path) -> io::Result<OwnedFd> {
    let plugin = rustix::net::socket_with(
        AddressFamily::UNIX,
        SocketType::SEQPACKET,
        SocketFlags::CLOEXEC | SocketFlags::NONBLOCK,
        None,
    )?;
    rustix::net::connect(&plugin, &SocketAddrUnix::new(socket)?)?;
    Ok(plugin)
}

enum Heard {
    Press(Press),
    Unknown,
    Nothing,
    Gone,
}

fn next_heard(plugin: &OwnedFd) -> Heard {
    let mut strike = [0_u8; STRIKE_BYTES];
    match rustix::net::recv(plugin, &mut strike, RecvFlags::empty()) {
        Ok((STRIKE_BYTES, _)) => Press::from_wire(strike).map_or(Heard::Unknown, Heard::Press),
        Ok((0, _)) => Heard::Gone,
        Ok(_) | Err(Errno::INTR) => Heard::Unknown,
        Err(Errno::AGAIN) => Heard::Nothing,
        Err(_) => Heard::Gone,
    }
}

#[derive(Debug)]
pub(super) struct Presses {
    socket: PathBuf,
    source: Source,
}

impl Presses {
    pub(super) fn from_hyprland() -> io::Result<Presses> {
        Presses::from_socket(socket::instance_dir()?.join(PLUGIN_SOCKET))
    }

    fn from_socket(socket: PathBuf) -> io::Result<Presses> {
        Ok(Presses {
            source: Source::find(&socket)?,
            socket,
        })
    }

    #[must_use]
    pub(super) fn as_fd(&self) -> BorrowedFd<'_> {
        match &self.source {
            Source::Plugin(fd) | Source::FolderUntilThePluginIsThere(fd) => fd.as_fd(),
        }
    }

    pub(super) fn read(&mut self) -> io::Result<Vec<Press>> {
        let mut presses = Vec::new();
        match &self.source {
            Source::Plugin(plugin) => loop {
                match next_heard(plugin) {
                    Heard::Press(press) => presses.push(press),
                    Heard::Unknown => {}
                    Heard::Nothing => return Ok(presses),
                    Heard::Gone => break,
                }
            },
            Source::FolderUntilThePluginIsThere(folder) => {
                let mut events = [0_u8; FOLDER_EVENTS_BYTES];
                match rustix::io::read(folder, &mut events) {
                    Ok(_) => {}
                    Err(Errno::AGAIN | Errno::INTR) => return Ok(presses),
                    Err(error) => return Err(error.into()),
                }
            }
        }
        self.source = Source::find(&self.socket)?;
        Ok(presses)
    }
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::fs;
    use std::process;

    use rustix::net::SendFlags;

    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn made(name: &str) -> Folder {
            let folder = env::temp_dir().join(format!("smoothie-clicks-{}-{name}", process::id()));
            fs::create_dir_all(&folder).unwrap();
            Folder(folder)
        }

        fn socket(&self) -> PathBuf {
            self.0.join(PLUGIN_SOCKET)
        }

        fn plugin_loaded(&self) -> OwnedFd {
            let early = self.0.join("early");
            let plugin = rustix::net::socket_with(
                AddressFamily::UNIX,
                SocketType::SEQPACKET,
                SocketFlags::CLOEXEC,
                None,
            )
            .unwrap();
            rustix::net::bind(&plugin, &SocketAddrUnix::new(&early).unwrap()).unwrap();
            rustix::net::listen(&plugin, 4).unwrap();
            fs::rename(&early, self.socket()).unwrap();
            plugin
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).ok();
        }
    }

    fn strike(listener: &OwnedFd, kind: u8, motion: u8, pair: u16) {
        let [low, high] = pair.to_ne_bytes();
        rustix::net::send(listener, &[kind, motion, low, high], SendFlags::empty()).unwrap();
    }

    #[test]
    fn strikes_are_read_and_unknown_ones_skipped() {
        let folder = Folder::made("strikes");
        let plugin = folder.plugin_loaded();
        let mut presses = Presses::from_socket(folder.socket()).unwrap();
        let listener = rustix::net::accept(&plugin).unwrap();
        assert_eq!(presses.read().unwrap(), []);
        strike(&listener, 1, 0, 300);
        strike(&listener, 9, 0, 301);
        strike(&listener, 5, 1, 302);
        let space = Press {
            input: Input::Space,
            motion: Motion::Down,
            pair: 300,
        };
        let right = Press {
            input: Input::RightButton,
            motion: Motion::Up,
            pair: 302,
        };
        assert_eq!(presses.read().unwrap(), [space, right]);
    }

    #[test]
    fn a_plugin_that_loads_later_or_again_is_found() {
        let folder = Folder::made("reload");
        let mut presses = Presses::from_socket(folder.socket()).unwrap();
        assert_eq!(presses.read().unwrap(), []);
        for pair in [1, 2] {
            let plugin = folder.plugin_loaded();
            assert_eq!(presses.read().unwrap(), []);
            let listener = rustix::net::accept(&plugin).unwrap();
            strike(&listener, 0, 0, pair);
            assert_eq!(presses.read().unwrap()[0].pair, pair);
            fs::remove_file(folder.socket()).unwrap();
            drop((listener, plugin));
            assert_eq!(presses.read().unwrap(), []);
        }
    }

    #[test]
    fn no_hyprland_folder_is_an_error() {
        assert!(Presses::from_socket("/nonexistent/smoothie-clicks.sock".into()).is_err());
    }
}
