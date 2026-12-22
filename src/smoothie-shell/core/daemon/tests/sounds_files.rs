#![expect(
    clippy::unwrap_used,
    reason = "a test stops at the first value it didn't expect, at the line that met it"
)]

pub mod common;

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process;
use std::thread;
use std::time::Duration;

use common::{Core, LONG_WAIT, calls, eventually, logging_script, remove_dir_if_present, snap};
use serde_json::json;
use smoothie_core_proto::Role;

const CATALOG: &str = r#"name = "Smoothie · Belén"
repo = "someone/sounds"
commit = "66ee3d17a8ff1ba0fd5c76303a7b860a19542c79"

[sounds]
message = "message.wav"
x-smoothie-key = "key.wav"
"#;
const HOLD: &str = "hold-downloads";
const SAVES_A_WAV: &str = "while [ -e \"$(dirname \"$0\")/hold-downloads\" ]; do sleep 0.05; done
while [ $# -gt 1 ]; do [ \"$1\" = -o ] && out=$2; shift; done
printf 'RIFF____WAVEfmt ' > \"$out\"
printf 200";
const DECODED_A_FILE: &str = "decoded a file";
const PLAYS_FOR_A_WHILE: &str = "case \"$*\" in *s16le*)
    [ -e \"$5\" ] && echo 'decoded a file' >> \"$(dirname \"$0\")/calls\"
    exit 1;;
esac
echo out_time_us=100000";

struct Machine {
    root: PathBuf,
}

impl Machine {
    fn new(name: &str) -> Machine {
        let root = env::temp_dir().join(format!("smoothie-sounds-files-{}-{name}", process::id()));
        remove_dir_if_present(&root);
        let machine = Machine { root };
        let bin = machine.bin();
        fs::create_dir_all(&bin).unwrap();
        logging_script(&bin, "curl", SAVES_A_WAV);
        logging_script(&bin, "ffmpeg", PLAYS_FOR_A_WHILE);
        logging_script(&bin, "pw-play", "");
        let themes = machine.root.join("prefix/share/smoothie/theme/sounds");
        fs::create_dir_all(&themes).unwrap();
        fs::write(themes.join("smoothie-belen.toml"), CATALOG).unwrap();
        machine
    }

    fn bin(&self) -> PathBuf {
        self.root.join("bin")
    }

    fn catalog(&self) -> PathBuf {
        self.root
            .join("prefix/share/smoothie/theme/sounds/smoothie-belen.toml")
    }

    fn placed(&self, file: &str) -> PathBuf {
        self.root.join("data/sounds/smoothie/stereo").join(file)
    }

    fn message_sound(&self) -> PathBuf {
        self.placed("message.wav")
    }

    fn key_sound(&self) -> PathBuf {
        self.placed("x-smoothie-key.wav")
    }

    fn core(&self, prefix: &str, modules: &str) -> Core {
        let path = format!("{}:/usr/bin:/bin", self.bin().display());
        Core::start_with(
            &["--modules", modules],
            &[
                ("SMOOTHIE_PREFIX", self.root.join(prefix).to_str().unwrap()),
                (
                    "XDG_CONFIG_HOME",
                    self.root.join("config").to_str().unwrap(),
                ),
                ("XDG_DATA_HOME", self.root.join("data").to_str().unwrap()),
                ("PATH", &path),
            ],
        )
    }

    fn core_with_its_sounds_placed(&self) -> Core {
        let core = self.core("prefix", "sounds");
        eventually(LONG_WAIT, || {
            self.message_sound().exists() && snap(&core.socket(), "sounds")["bytes"] != 0
        });
        core
    }

    fn core_with_a_key_sound(&self) -> Core {
        let core = self.core_with_its_sounds_placed();
        core.client(Role::Ctl)
            .call(
                "sounds.pick",
                json!({"event": "x-smoothie-key", "id": "smoothie-belen"}),
            )
            .unwrap()
            .unwrap();
        core
    }

    fn times_called(&self, what: &str) -> usize {
        calls(&self.bin())
            .iter()
            .filter(|call| call.starts_with(what))
            .count()
    }
}

impl Drop for Machine {
    fn drop(&mut self) {
        remove_dir_if_present(&self.root);
    }
}

#[test]
fn a_core_without_a_catalog_keeps_the_sounds_on_disk() {
    let machine = Machine::new("no-catalog");
    drop(machine.core_with_its_sounds_placed());
    let index = machine.root.join("data/sounds/smoothie/sources.json");
    let listed = fs::read_to_string(&index).unwrap();

    let core = machine.core("no-prefix", "sounds");
    let mut ctl = core.client(Role::Ctl);
    ctl.call("sounds.pick", json!({"event": "bell", "id": "none"}))
        .unwrap()
        .unwrap_err();

    assert!(machine.message_sound().exists());
    assert_eq!(fs::read_to_string(&index).unwrap(), listed);
}

#[test]
fn a_sound_whose_file_is_gone_is_fetched_again_when_it_should_play() {
    let machine = Machine::new("gone");
    let core = machine.core_with_its_sounds_placed();
    let mut ctl = core.client(Role::Ctl);
    fs::remove_file(machine.message_sound()).unwrap();

    ctl.call("sounds.play", json!({"event": "message"}))
        .unwrap()
        .unwrap();
    eventually(LONG_WAIT, || machine.message_sound().exists());
    assert_eq!(machine.times_called("pw-play"), 0);

    eventually(LONG_WAIT, || {
        ctl.call("sounds.play", json!({"event": "message"}))
            .unwrap()
            .unwrap();
        machine.times_called("pw-play") > 0
    });
}

#[test]
fn a_catalog_that_goes_away_during_a_download_keeps_the_sounds_on_disk() {
    let machine = Machine::new("goes-away");
    let core = machine.core_with_its_sounds_placed();
    let themes = || snap(&core.socket(), "sounds.catalog")["themes"].clone();
    let downloads = machine.times_called("curl");
    fs::write(machine.bin().join(HOLD), "").unwrap();

    fs::write(machine.catalog(), CATALOG.replace("66ee", "77ee")).unwrap();
    eventually(LONG_WAIT, || machine.times_called("curl") > downloads);
    let renamed = CATALOG.replace("\"Smoothie · Belén\"", "\"Renamed\"");
    fs::write(machine.catalog(), renamed).unwrap();
    eventually(LONG_WAIT, || themes()[0]["name"] == "Renamed");
    fs::remove_file(machine.catalog()).unwrap();
    eventually(LONG_WAIT, || themes() == json!([]));
    fs::remove_file(machine.bin().join(HOLD)).unwrap();

    let refused = core
        .client(Role::Ctl)
        .call("sounds.pick", json!({"event": "bell", "id": "none"}))
        .unwrap()
        .unwrap_err();
    assert_eq!(refused.code, "unavailable");
    assert!(machine.message_sound().exists());
}

#[test]
fn a_key_sound_fetched_again_at_start_reaches_clicks() {
    let machine = Machine::new("key");
    drop(machine.core_with_a_key_sound());
    fs::remove_file(machine.key_sound()).unwrap();
    let downloads = machine.times_called("curl");
    fs::write(machine.bin().join(HOLD), "").unwrap();

    let _core = machine.core("prefix", "sounds,clicks");
    eventually(LONG_WAIT, || machine.times_called("curl") > downloads);
    fs::remove_file(machine.bin().join(HOLD)).unwrap();
    eventually(LONG_WAIT, || machine.times_called(DECODED_A_FILE) > 0);
}

#[test]
fn a_damaged_key_sound_replaced_at_start_reaches_clicks() {
    let machine = Machine::new("damaged");
    drop(machine.core_with_a_key_sound());
    fs::write(machine.key_sound(), "").unwrap();
    fs::write(machine.bin().join(HOLD), "").unwrap();

    let _core = machine.core("prefix", "sounds,clicks");
    eventually(LONG_WAIT, || machine.times_called(DECODED_A_FILE) > 0);
    let before = machine.times_called(DECODED_A_FILE);
    fs::remove_file(machine.bin().join(HOLD)).unwrap();
    eventually(LONG_WAIT, || machine.times_called(DECODED_A_FILE) > before);
}

#[test]
fn a_key_sound_lost_while_running_is_fetched_when_clicks_is_told() {
    let machine = Machine::new("lost");
    let core = machine.core_with_a_key_sound();
    fs::remove_file(machine.key_sound()).unwrap();
    core.client(Role::Ctl)
        .call("sounds.volume", json!({"group": "system", "level": 0.4}))
        .unwrap()
        .unwrap();
    eventually(LONG_WAIT, || machine.key_sound().exists());
}

#[test]
fn a_fetch_that_fails_is_not_repeated_by_every_sound() {
    let machine = Machine::new("failing");
    logging_script(&machine.bin(), "curl", "exit 22");
    let core = machine.core("prefix", "sounds");
    let mut ctl = core.client(Role::Ctl);
    let mut play_for_a_while = || {
        for _ in 0..5 {
            ctl.call("sounds.play", json!({"event": "message"}))
                .unwrap()
                .unwrap();
            thread::sleep(Duration::from_millis(200));
        }
        machine.times_called("curl")
    };
    let after_one_more_try = play_for_a_while();
    assert!(after_one_more_try > 0);
    assert_eq!(play_for_a_while(), after_one_more_try);
}

#[test]
fn a_theme_gone_from_the_catalog_keeps_its_sounds_until_another_is_chosen() {
    let machine = Machine::new("theme-gone");
    let other = machine.catalog().with_file_name("other.toml");
    let sounds = CATALOG
        .replace("Smoothie · Belén", "Other")
        .replace("message = \"message.wav\"", "bell = \"bell.wav\"");
    fs::write(&other, sounds).unwrap();
    let bell = machine.placed("bell.wav");
    let core = machine.core_with_its_sounds_placed();
    let mut ctl = core.client(Role::Ctl);
    ctl.call("sounds.theme", json!({"id": "other"}))
        .unwrap()
        .unwrap();
    assert!(bell.exists());

    fs::remove_file(&other).unwrap();
    eventually(LONG_WAIT, || {
        snap(&core.socket(), "sounds.catalog")["themes"]
            .as_array()
            .unwrap()
            .len()
            == 1
    });
    ctl.call("sounds.pick", json!({"event": "message", "id": "none"}))
        .unwrap()
        .unwrap();
    assert!(bell.exists());
    drop(ctl);
    drop(core);

    let core = machine.core("prefix", "sounds");
    let mut ctl = core.client(Role::Ctl);
    ctl.call("sounds.pick", json!({"event": "message", "id": null}))
        .unwrap()
        .unwrap();
    assert!(bell.exists());
    assert_eq!(snap(&core.socket(), "sounds")["effective"]["bell"], "other");
    ctl.call("sounds.preview", json!({"event": "bell", "id": null}))
        .unwrap()
        .unwrap();
    ctl.call("sounds.theme", json!({"id": "smoothie-belen"}))
        .unwrap()
        .unwrap();
    assert!(!bell.exists());
}
