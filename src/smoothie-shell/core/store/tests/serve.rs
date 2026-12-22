#![expect(clippy::unwrap_used, reason = "a test stops at the first failed step")]

use std::fs;
use std::io::BufRead;
use std::io::BufReader;
use std::io::Write;
use std::path::Path;
use std::path::PathBuf;
use std::process::Child;
use std::process::ChildStdin;
use std::process::Command;
use std::process::Stdio;
use std::sync::mpsc;
use std::sync::mpsc::Receiver;
use std::thread;
use std::time::Duration;
use std::time::SystemTime;

use serde_json::Value;
use serde_json::json;
use smoothie_store_catalog::App;
use smoothie_store_catalog::AppEntry;
use smoothie_store_catalog::AppIndex;
use smoothie_store_catalog::AurBuild;
use smoothie_store_catalog::AurPackage;
use smoothie_store_catalog::Brand;
use smoothie_store_catalog::Categories;
use smoothie_store_catalog::Contents;
use smoothie_store_catalog::Details;
use smoothie_store_catalog::Kind;
use smoothie_store_catalog::Link;
use smoothie_store_catalog::Popularity;
use smoothie_store_catalog::Recent;
use smoothie_store_catalog::Release;
use smoothie_store_catalog::Screenshot;
use smoothie_store_catalog::Source;
use smoothie_store_catalog::Today;
use smoothie_store_catalog::TodayList;

const ANSWER_WITHIN: Duration = Duration::from_secs(10);
const DAY: Duration = Duration::from_hours(24);
const FIREFIX: usize = 0;
const GIMP: usize = 1;
const FIREFOX: usize = 2;
const INSTALLED_PACKAGES: &[(&str, &str)] = &[
    (
        "firefox-145.0-1",
        "%NAME%\nfirefox\n\n%VERSION%\n145.0-1\n\n%SIZE%\n250000000\n\n",
    ),
    (
        "localsend-bin-1.17.0-1",
        "%NAME%\nlocalsend-bin\n\n%VERSION%\n1.17.0-1\n\n",
    ),
    (
        "acl-2.3.2-1",
        "%NAME%\nacl\n\n%VERSION%\n2.3.2-1\n\n%REASON%\n1\n\n",
    ),
    (
        "mesa-25.2.0-1",
        "%NAME%\nmesa\n\n%VERSION%\n25.2.0-1\n\n%REASON%\n1\n\n",
    ),
];
const REPO_PACKAGES: &[(&str, &str)] = &[
    (
        "firefox-146.0-1",
        "%NAME%\nfirefox\n\n%VERSION%\n146.0-1\n\n%CSIZE%\n80000000\n\n",
    ),
    (
        "acl-2.3.3-1",
        "%NAME%\nacl\n\n%VERSION%\n2.3.3-1\n\n%CSIZE%\n150000\n\n",
    ),
    (
        "mesa-25.2.1-1",
        "%NAME%\nmesa\n\n%VERSION%\n25.2.1-1\n\n%CSIZE%\n30000000\n\n",
    ),
];

fn index(position: usize) -> AppIndex {
    AppIndex::try_from(position).unwrap()
}

fn entry(
    id: &'static str,
    name: &'static str,
    percent: f64,
    search: &'static str,
    categories: Vec<&'static str>,
) -> AppEntry<'static> {
    AppEntry {
        app: App {
            id,
            name,
            summary: "Does things",
            package: name,
            icon: None,
            popularity: Popularity::from_percent(percent),
            categories: Categories::of(&categories),
            source: Source::Repo,
            link: Link::Id,
            kind: Kind::Bare,
            full_page: false,
            brand: None,
        },
        search,
        details: Details {
            categories,
            ..Details::default()
        },
    }
}

fn firefox() -> AppEntry<'static> {
    let mut firefox = entry(
        "org.mozilla.firefox",
        "firefox",
        10.0,
        "firefox web browser firefox internet & chat",
        vec!["Network", "WebBrowser"],
    );
    firefox.app.kind = Kind::Rich;
    firefox.app.brand = Some(Brand {
        light: [0xff, 0x95, 0x00],
        dark: [0x80, 0x4a, 0x00],
    });
    firefox.details.description = vec!["Browses the web."];
    firefox.details.homepage = Some("firefox.com");
    firefox.details.screenshots = vec![Screenshot {
        url: "https://example.org/firefox.png",
        width: 1280,
        height: 720,
        blurhash: "LEHV6nWB2yk8",
    }];
    firefox.details.releases = vec![Release {
        version: "130.0",
        date: SystemTime::now(),
        text: "Faster.",
    }];
    firefox
}

fn claude_extension() -> AppEntry<'static> {
    let mut claude = entry(
        "smoothie-ext-claude",
        "Claude",
        1.0,
        "claude claude code sessions extension",
        Vec::new(),
    );
    claude.app.package = "smoothie-ext-claude";
    claude
}

fn catalog_bytes() -> Vec<u8> {
    let apps = vec![
        entry(
            "org.example.Firefix",
            "firefix",
            50.0,
            "firefix notes firefix office",
            vec!["Office"],
        ),
        entry(
            "org.gimp.GIMP",
            "gimp",
            30.0,
            "gimp image editor gimp graphics & photography",
            vec!["Graphics"],
        ),
        firefox(),
        claude_extension(),
    ];
    let today = Today {
        day: Some(index(FIREFOX)),
        week: vec![index(GIMP), index(FIREFIX)],
        lists: vec![TodayList {
            title: "Browse the web",
            apps: vec![index(FIREFOX)],
        }],
        recent: vec![
            Recent {
                app: index(FIREFOX),
                version: "130.0",
                date: SystemTime::now() - DAY * 3,
            },
            Recent {
                app: index(GIMP),
                version: "3.0.4",
                date: SystemTime::now() - DAY,
            },
        ],
    };
    let aur = vec![AurPackage {
        name: "firefox-esr-bin",
        summary: "Firefox, extended support",
        popularity: Popularity::from_percent(0.5),
        votes: 40,
        out_of_date: false,
        build: AurBuild::Binary,
    }];
    let contents = Contents {
        built: SystemTime::now(),
        apps,
        today,
        aur,
        popularity: Vec::new(),
    };
    smoothie_store_catalog::write(&contents).unwrap()
}

fn write_packages(pacman: &Path) {
    for (folder, desc) in INSTALLED_PACKAGES {
        let entry = pacman.join("local").join(folder);
        fs::create_dir_all(&entry).unwrap();
        fs::write(entry.join("desc"), desc).unwrap();
    }
    write_list(pacman, REPO_PACKAGES, SystemTime::now());
}

fn write_list(db_folder: &Path, packages: &[(&str, &str)], changed: SystemTime) {
    let sync_folder = db_folder.join(smoothie_pacman::SYNC_FOLDER);
    fs::create_dir_all(&sync_folder).unwrap();
    let first_repo = smoothie_pacman::configured_repos()
        .unwrap()
        .into_iter()
        .find(|repo| repo != "smoothie")
        .unwrap();
    let repo_db = smoothie_pacman::db_file(&sync_folder, &first_repo);
    fs::write(&repo_db, smoothie_pacman::fixtures::desc_tar(packages)).unwrap();
    fs::File::options()
        .write(true)
        .open(repo_db)
        .unwrap()
        .set_modified(changed)
        .unwrap();
}

struct Store {
    child: Child,
    input: ChildStdin,
    lines: Receiver<Value>,
}

impl Store {
    fn started(test: &str) -> Store {
        Store::started_with(test, |_| {})
    }

    fn started_with(test: &str, packages: impl FnOnce(&Path)) -> Store {
        let cache = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(test);
        let folder = cache.join("smoothie/store");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("catalog-v1.mcat"), catalog_bytes()).unwrap();
        Store::in_folder(&cache, packages)
    }

    fn in_folder(cache: &Path, packages: impl FnOnce(&Path)) -> Store {
        let pacman = cache.join("pacman");
        fs::create_dir_all(pacman.join("local")).unwrap();
        packages(&pacman);
        let mut child = Command::new(env!("CARGO_BIN_EXE_smoothie-store"))
            .arg("serve")
            .env("SMOOTHIE_PREFIX", cache.join("prefix"))
            .env("XDG_CACHE_HOME", cache)
            .env("XDG_STATE_HOME", cache)
            .env("SMOOTHIE_STORE_PACMAN_DB", &pacman)
            .env("SMOOTHIE_STORE_HELD", cache.join("held"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        let (sent, lines) = mpsc::channel();
        thread::spawn(move || {
            for line in output.lines() {
                sent.send(serde_json::from_str(&line.unwrap()).unwrap())
                    .unwrap();
            }
        });
        let input = child.stdin.take().unwrap();
        Store {
            child,
            input,
            lines,
        }
    }

    fn call(&mut self, id: u64, op: &str, args: &Value) {
        let line = json!({"id": id, "op": op, "args": args});
        writeln!(self.input, "{line}").unwrap();
    }

    fn pushed(&self, topic: &str, wanted: impl Fn(&Value) -> bool) -> Value {
        loop {
            let message = self.lines.recv_timeout(ANSWER_WITHIN).unwrap();
            let note = &message["note"];
            if note["topic"] == topic {
                let value = if note["snap"].is_null() {
                    note["list"].clone()
                } else {
                    note["snap"].clone()
                };
                if wanted(&value) {
                    return value;
                }
            }
        }
    }

    fn finished(mut self) {
        drop(self.input);
        assert!(self.child.wait().unwrap().success());
    }
}

fn ids(rows: &Value, key: &str) -> Vec<String> {
    rows.as_array()
        .unwrap()
        .iter()
        .map(|row| row[key].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn the_shipped_catalog_fills_the_store_until_one_is_fetched() {
    let cache = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("shipped-catalog");
    let shipped = cache.join("prefix/share/smoothie/store-data");
    fs::create_dir_all(&shipped).unwrap();
    fs::write(shipped.join("catalog-v1.mcat"), catalog_bytes()).unwrap();
    let mut store = Store::in_folder(&cache, |_| {});
    store.call(1, "follow", &json!({}));
    let state = store.pushed("store", |_| true);
    assert_eq!(state["catalog"]["ready"], true);
    store.finished();
}

#[test]
fn the_catalog_fills_the_front_page_and_sidebar() {
    let mut store = Store::started("front-page");
    store.call(1, "follow", &json!({}));
    let state = store.pushed("store", |_| true);
    assert_eq!(state["backend"], "ready");
    assert_eq!(state["catalog"]["ready"], true);
    let categories = store.pushed("store.categories", |_| true);
    let names = ids(&categories["items"], "id");
    assert_eq!(names.len(), 8);
    assert_eq!(names[0], "graphics");
    let today = store.pushed("store.today", |_| true);
    assert_eq!(today["day"]["app"], "org.mozilla.firefox");
    assert_eq!(
        today["day"]["brand"],
        json!({"light": "#ff9500", "dark": "#804a00"})
    );
    assert_eq!(today["day"]["state"], "available");
    assert_eq!(
        today["day"]["shot"]["url"],
        "https://example.org/firefox.png"
    );
    assert_eq!(
        ids(&today["week"], "app"),
        ["org.gimp.GIMP", "org.example.Firefix"]
    );
    assert_eq!(
        ids(&today["lists"][0]["rows"], "id"),
        ["org.mozilla.firefox"]
    );
    assert_eq!(
        ids(&today["recent"], "id"),
        ["org.gimp.GIMP", "org.mozilla.firefox"]
    );
    assert_eq!(today["date"].as_str().unwrap().len(), "2026-11-29".len());
    let recent = store.pushed("store.recent", |_| true);
    assert_eq!(recent[0]["version"], "3.0.4");
    store.finished();
}

#[test]
fn opened_families_get_their_rows_and_pages() {
    let mut store = Store::started("families");
    store.call(1, "follow", &json!({}));
    store.call(
        2,
        "open",
        &json!({"topic": "store.category/internet", "args": ["internet"]}),
    );
    let rows = store.pushed("store.category/internet", |_| true);
    assert_eq!(ids(&rows, "id"), ["org.mozilla.firefox"]);
    let topic = "store.app/org.mozilla.firefox";
    store.call(
        3,
        "open",
        &json!({"topic": topic, "args": ["org.mozilla.firefox"]}),
    );
    let page = store.pushed(topic, |_| true);
    assert_eq!(page["kind"], "rich");
    assert_eq!(page["button"]["label"], "Install");
    assert_eq!(page["button"]["subtitle"], "Arch Linux");
    assert_eq!(page["description"][0], "Browses the web.");
    assert_eq!(page["releases"][0]["version"], "130.0");
    assert!(page["button"]["disabled"].is_null());
    let topic = "store.app/pkg%3Afirefox-esr-bin";
    store.call(
        4,
        "open",
        &json!({"topic": topic, "args": ["pkg:firefox-esr-bin"]}),
    );
    let page = store.pushed(topic, |_| true);
    assert_eq!(page["kind"], "bare");
    assert_eq!(page["button"]["subtitle"], "AUR · ready-made");
    store.finished();
}

#[test]
fn search_puts_typo_matches_below_exact_ones() {
    let mut store = Store::started("search");
    store.call(1, "follow", &json!({}));
    store.call(2, "query", &json!({"gen": 7, "text": "Firefox"}));
    let results = store.pushed("store.results", |value| value["gen"] == 7);
    assert_eq!(
        ids(&results["apps"], "id"),
        ["org.mozilla.firefox", "org.example.Firefix"]
    );
    assert_eq!(ids(&results["packages"], "id"), ["pkg:firefox-esr-bin"]);
    assert_eq!(results["packages_first"], false);
    assert_eq!(results["more"], false);
    store.finished();
}

#[test]
fn search_finds_an_app_by_the_name_of_its_package() {
    let mut store = Store::started("search-by-package");
    store.call(1, "follow", &json!({}));
    store.call(
        2,
        "query",
        &json!({"gen": 9, "text": "smoothie-ext-claude"}),
    );
    let results = store.pushed("store.results", |value| value["gen"] == 9);
    assert_eq!(ids(&results["apps"], "id"), ["smoothie-ext-claude"]);
    assert_eq!(results["packages_first"], false);
    store.finished();
}

#[test]
fn search_puts_packages_first_when_a_name_matches_better_than_any_app() {
    let mut store = Store::started("search-packages");
    store.call(1, "follow", &json!({}));
    store.call(2, "query", &json!({"gen": 8, "text": "firefox-esr"}));
    let results = store.pushed("store.results", |value| value["gen"] == 8);
    assert_eq!(ids(&results["packages"], "id"), ["pkg:firefox-esr-bin"]);
    assert_eq!(results["packages_first"], true);
    store.finished();
}

#[test]
fn installed_lists_app_updates_as_rows_and_folds_system_packages() {
    let mut store = Store::started_with("installed", write_packages);
    store.call(1, "follow", &json!({}));
    let installed = store.pushed("store.installed", |_| true);
    assert_eq!(
        installed["updates"],
        json!({"count": 3, "apps": 1, "system": 2, "bytes": 110_150_000, "restart": true})
    );
    assert_eq!(installed["count"], 2);
    assert_eq!(installed["summary"], "3 updates · 111 MB · restart needed");
    let rows = store.pushed("store.installed.rows", |_| true);
    assert_eq!(
        ids(&rows, "id"),
        [
            "org.mozilla.firefox",
            "org.mozilla.firefox",
            "pkg:localsend-bin"
        ]
    );
    assert_eq!(rows[0]["to"], "146.0-1");
    let system = store.pushed("store.installed.system", |_| true);
    assert_eq!(
        system,
        json!([
            {"id": "acl", "name": "acl", "from": "2.3.2-1", "to": "2.3.3-1"},
            {"id": "mesa", "name": "mesa", "from": "25.2.0-1", "to": "25.2.1-1"},
        ])
    );
    store.finished();
}

#[test]
fn updates_only_the_check_has_downloaded_reach_an_open_store() {
    let mut own_lists = PathBuf::new();
    let mut store = Store::started_with("checked-updates", |pacman| {
        write_packages(pacman);
        write_list(pacman, &[], SystemTime::now() - DAY * 2);
        own_lists = pacman.parent().unwrap().join("smoothie/store");
        write_list(&own_lists, REPO_PACKAGES, SystemTime::now() - DAY * 3);
    });
    store.call(1, "follow", &json!({}));
    let installed = store.pushed("store.installed", |_| true);
    assert_eq!(installed["updates"]["count"], 0);
    write_list(&own_lists, REPO_PACKAGES, SystemTime::now() - DAY);
    fs::write(own_lists.join("lists-changed"), "").unwrap();
    store.pushed("store.installed", |page| page["updates"]["count"] == 3);
    store.finished();
}

#[test]
fn installed_lists_skipped_packages_after_the_updates_and_says_so() {
    let mut store = Store::started_with("installed-skipped", |pacman| {
        write_packages(pacman);
        let held = pacman.parent().unwrap().join("held");
        fs::write(held, "firefox\t146.0-1\nmesa\t25.2.1-1\n").unwrap();
    });
    store.call(1, "follow", &json!({}));
    let installed = store.pushed("store.installed", |_| true);
    assert_eq!(installed["updates"]["count"], 1);
    assert_eq!(installed["updates"]["apps"], 0);
    assert_eq!(installed["held"], json!({"apps": 1, "system": 1}));
    assert_eq!(
        installed["summary"],
        "1 update · 150 KB · no restart needed · firefox 146.0 and 1 more are skipped"
    );
    let rows = store.pushed("store.installed.rows", |_| true);
    assert_eq!(
        ids(&rows, "id"),
        [
            "org.mozilla.firefox",
            "org.mozilla.firefox",
            "pkg:localsend-bin"
        ]
    );
    assert_eq!(
        rows[0]["held"],
        json!({"undone": "146.0", "offered": "146.0", "installed": "145.0"})
    );
    assert!(rows[1]["held"].is_null());
    let system = store.pushed("store.installed.system", |_| true);
    assert_eq!(
        system,
        json!([
            {"id": "acl", "name": "acl", "from": "2.3.2-1", "to": "2.3.3-1"},
            {"id": "mesa", "name": "mesa", "from": "25.2.0", "to": "25.2.1", "held": true},
        ])
    );
    store.finished();
}

#[test]
fn extensions_are_listed_on_their_own_and_marked_on_every_row() {
    let mut store = Store::started("extensions");
    store.call(1, "follow", &json!({}));
    let today = store.pushed("store.today", |_| true);
    assert_eq!(today["day"]["extension"], false);
    let extensions = store.pushed("store.extensions", |_| true);
    assert_eq!(ids(&extensions, "id"), ["smoothie-ext-claude"]);
    assert_eq!(extensions[0]["extension"], true);
    assert_eq!(extensions[0]["state"], "available");
    store.call(2, "query", &json!({"gen": 9, "text": "claude"}));
    let results = store.pushed("store.results", |value| value["gen"] == 9);
    assert_eq!(ids(&results["apps"], "id"), ["smoothie-ext-claude"]);
    assert_eq!(results["apps"][0]["extension"], true);
    let topic = "store.app/smoothie-ext-claude";
    store.call(
        3,
        "open",
        &json!({"topic": topic, "args": ["smoothie-ext-claude"]}),
    );
    let page = store.pushed(topic, |_| true);
    assert_eq!(page["extension"], true);
    assert_eq!(page["button"]["subtitle"], "Smoothie");
    store.call(4, "query", &json!({"gen": 10, "text": "Firefox"}));
    let results = store.pushed("store.results", |value| value["gen"] == 10);
    assert_eq!(results["apps"][0]["extension"], false);
    assert_eq!(results["packages"][0]["extension"], false);
    store.finished();
}

#[test]
fn extension_packages_without_a_catalog_app_are_listed_and_installed_ones_shown() {
    let mut store = Store::started_with("extensions-live", |pacman| {
        let notes = pacman.join("local").join("smoothie-ext-notes-1.0-1");
        fs::create_dir_all(&notes).unwrap();
        fs::write(
            notes.join("desc"),
            "%NAME%\nsmoothie-ext-notes\n\n%VERSION%\n1.0-1\n\n%REASON%\n1\n\n",
        )
        .unwrap();
        let offered = [
            (
                "smoothie-ext-notes-1.0-1",
                "%NAME%\nsmoothie-ext-notes\n\n%VERSION%\n1.0-1\n\n",
            ),
            (
                "smoothie-ext-weather-1.0-1",
                "%NAME%\nsmoothie-ext-weather\n\n%VERSION%\n1.0-1\n\n",
            ),
        ];
        write_list(pacman, &offered, SystemTime::now());
    });
    store.call(1, "follow", &json!({}));
    let extensions = store.pushed("store.extensions", |_| true);
    assert_eq!(
        ids(&extensions, "id"),
        [
            "smoothie-ext-claude",
            "pkg:smoothie-ext-notes",
            "pkg:smoothie-ext-weather"
        ]
    );
    assert_eq!(extensions[1]["extension"], true);
    assert_eq!(extensions[1]["state"], "installed");
    assert_eq!(extensions[2]["state"], "available");
    let rows = store.pushed("store.installed.rows", |_| true);
    assert_eq!(ids(&rows, "id"), ["pkg:smoothie-ext-notes"]);
    assert_eq!(rows[0]["extension"], true);
    let topic = "store.app/pkg%3Asmoothie-ext-weather";
    store.call(
        2,
        "open",
        &json!({"topic": topic, "args": ["pkg:smoothie-ext-weather"]}),
    );
    let page = store.pushed(topic, |_| true);
    assert_eq!(page["kind"], "bare");
    assert_eq!(page["extension"], true);
    store.finished();
}
