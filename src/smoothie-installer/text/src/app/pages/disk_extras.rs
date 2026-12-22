use smoothie_install_proto::Availability;
use smoothie_install_proto::Disk;
use smoothie_install_proto::DiskId;
use smoothie_install_proto::HomeChoice;
use smoothie_install_proto::PlanOptions;
use smoothie_install_proto::SwapChoice;

use super::disk_option::OptionId;
use super::disk_option::SIZE_LEAP;
use super::disk_option::SIZE_STEP;
use crate::app::flow::Flow;
use crate::draw::Para;
use crate::draw::Piece;
use crate::draw::Row;
use crate::draw::Tone;
use crate::format;
use crate::input::Key;
use crate::words;
use crate::words::disk;

const GIB: u64 = 1 << 30;
const SWAP_SIZES: [u64; 5] = [4 * GIB, 8 * GIB, 16 * GIB, 32 * GIB, 64 * GIB];
const ROOT_LEAST: u64 = 40_000_000_000;
const SUB_INDENT: u16 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExtraControl {
    More,
    Room,
    Home,
    Swap,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Extras {
    pub(crate) open: bool,
    pub(crate) room_bytes: Option<u64>,
    pub(crate) home: HomeChoice,
    pub(crate) swap: SwapChoice,
}

impl Extras {
    #[must_use]
    pub(crate) fn options(&self) -> PlanOptions {
        PlanOptions {
            root_bytes: self.room_bytes,
            swap: self.swap,
            home: self.home.clone(),
        }
    }
}

impl Flow {
    pub(super) fn extra_controls(&self) -> Vec<ExtraControl> {
        let mut controls = vec![ExtraControl::More];
        if !self.disk.extras.open {
            return controls;
        }
        let sizes_itself = !matches!(self.disk.option, Some(OptionId::Shrink(_)));
        if sizes_itself && self.room_most() > ROOT_LEAST {
            controls.push(ExtraControl::Room);
        }
        if self.home_choices().len() > 1 {
            controls.push(ExtraControl::Home);
        }
        controls.push(ExtraControl::Swap);
        controls
    }

    pub(super) fn settle_extras(&mut self) {
        let most = self.room_most();
        let extras = &mut self.disk.extras;
        extras.room_bytes = extras
            .room_bytes
            .filter(|bytes| (ROOT_LEAST..most).contains(bytes));
        if !self.home_choices().contains(&self.disk.extras.home) {
            self.disk.extras.home = HomeChoice::Inside;
        }
    }

    pub(super) fn extra_key(&mut self, control: ExtraControl, key: &Key) {
        match control {
            ExtraControl::More => {
                if *key == Key::Char(' ') {
                    self.disk.extras.open = !self.disk.extras.open;
                    self.disk_settle();
                }
            }
            ExtraControl::Room => self.change_room(key),
            ExtraControl::Home => {
                let choices = self.home_choices();
                if let Some(next) = stepped(&choices, &self.disk.extras.home, key) {
                    self.disk.extras.home = next;
                }
            }
            ExtraControl::Swap => {
                let choices = swap_choices();
                if let Some(next) = stepped(&choices, &self.disk.extras.swap, key) {
                    self.disk.extras.swap = next;
                }
            }
        }
    }

    pub(super) fn extra_row(&self, control: ExtraControl) -> Row {
        let (title, value, sub) = match control {
            ExtraControl::More => {
                let mark = if self.disk.extras.open { "[x]" } else { "[ ]" };
                return Row::text(&format!("{mark} {}", disk::MORE), Tone::Strong);
            }
            ExtraControl::Room => {
                let value = self
                    .disk
                    .extras
                    .room_bytes
                    .map_or_else(|| disk::ROOM_ALL.to_owned(), format::bytes);
                (disk::SIZE, value, disk::ROOM_SUB)
            }
            ExtraControl::Home => (
                disk::HOME,
                self.home_name(&self.disk.extras.home),
                match self.disk.extras.home {
                    HomeChoice::Inside => disk::HOME_INSIDE_SUB,
                    HomeChoice::Disk { .. } => disk::HOME_DISK_SUB,
                    HomeChoice::Keep { .. } => disk::HOME_KEEP_SUB,
                },
            ),
            ExtraControl::Swap => {
                let (value, sub) = match self.disk.extras.swap {
                    SwapChoice::Auto => (disk::SWAP_AUTO.to_owned(), disk::SWAP_AUTO_SUB),
                    SwapChoice::None => (disk::SWAP_NONE.to_owned(), disk::SWAP_NONE_SUB),
                    SwapChoice::Size { bytes } => (format::bytes(bytes), disk::SWAP_SIZE_SUB),
                };
                (disk::SWAP, value, sub)
            }
        };
        Row::of(vec![
            Para::of(vec![
                Piece::new(&format!("{title}: "), Tone::Strong),
                Piece::new(&format!("< {value} >"), Tone::Plain),
            ]),
            Para::text(sub, Tone::Quiet).indented(SUB_INDENT),
        ])
    }

    fn change_room(&mut self, key: &Key) {
        let most = self.room_most();
        let now = self.disk.extras.room_bytes.unwrap_or(most);
        let wanted = match key {
            Key::Right => now.saturating_add(SIZE_STEP),
            Key::Left => now.saturating_sub(SIZE_STEP),
            Key::PageUp => now.saturating_add(SIZE_LEAP),
            Key::PageDown => now.saturating_sub(SIZE_LEAP),
            Key::Home => ROOT_LEAST,
            Key::End => most,
            _ => return,
        };
        let stepped = (wanted / SIZE_STEP * SIZE_STEP).max(ROOT_LEAST);
        self.disk.extras.room_bytes = (wanted < most && stepped < most).then_some(stepped);
    }

    fn room_most(&self) -> u64 {
        self.disk.smoothie_bytes
    }

    fn home_choices(&self) -> Vec<HomeChoice> {
        let mut choices = vec![HomeChoice::Inside];
        for entry in self.disks() {
            let Some(sequence) = entry.sequence else {
                continue;
            };
            let is_target = self.disk.disk.as_ref() == Some(&entry.id);
            if !is_target && matches!(entry.whole, Availability::Available) {
                choices.push(HomeChoice::Disk {
                    disk: entry.id.clone(),
                    sequence,
                });
            }
            let kept = entry
                .partitions
                .iter()
                .filter(|part| part.can_be_home)
                .filter_map(|part| part.number)
                .filter(|number| !is_target || !self.goes_away(*number));
            choices.extend(kept.map(|partition| HomeChoice::Keep {
                disk: entry.id.clone(),
                sequence,
                partition,
            }));
        }
        choices
    }

    fn goes_away(&self, number: u32) -> bool {
        match self.disk.option {
            Some(OptionId::Whole) | None => true,
            Some(OptionId::Replace(changed) | OptionId::Shrink(changed)) => changed == number,
            Some(OptionId::Free(_)) => false,
        }
    }

    fn home_name(&self, home: &HomeChoice) -> String {
        match home {
            HomeChoice::Inside => disk::HOME_INSIDE.to_owned(),
            HomeChoice::Disk { disk: id, .. } => self
                .disk_with(id)
                .map_or_else(String::new, |entry| disk::home_erases(&entry.model)),
            HomeChoice::Keep {
                disk: id,
                partition,
                ..
            } => self
                .disk_with(id)
                .and_then(|entry| {
                    let part = entry
                        .partitions
                        .iter()
                        .find(|part| part.number == Some(*partition))?;
                    Some(disk::home_keeps(
                        &words::contents_name(part),
                        &format::bytes(part.size_bytes),
                        &entry.model,
                    ))
                })
                .unwrap_or_default(),
        }
    }

    fn disk_with(&self, id: &DiskId) -> Option<&Disk> {
        self.disks().iter().find(|entry| entry.id == *id)
    }
}

fn swap_choices() -> Vec<SwapChoice> {
    let mut choices = vec![SwapChoice::Auto, SwapChoice::None];
    choices.extend(SWAP_SIZES.map(|bytes| SwapChoice::Size { bytes }));
    choices
}

fn stepped<Choice: Clone + PartialEq>(
    choices: &[Choice],
    now: &Choice,
    key: &Key,
) -> Option<Choice> {
    let at = choices.iter().position(|choice| choice == now).unwrap_or(0);
    let next = match key {
        Key::Left => at.checked_sub(1)?,
        Key::Right => at + 1,
        _ => return None,
    };
    choices.get(next).cloned()
}
