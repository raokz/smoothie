use std::env;
use std::fs;
use std::process;
use std::sync::atomic::AtomicU32;
use std::sync::atomic::Ordering;
use std::time::SystemTime;

use smoothie_store_catalog::Contents;
use smoothie_store_catalog::Today;

use super::*;
use crate::firmware::FirmwareWaiting;
use crate::pacman::PackageDbs;

const WEATHER_DESC: &str =
    "%NAME%\nsmoothie-ext-weather\n\n%VERSION%\n1.0-1\n\n%DESC%\nThe forecast\n\n";

static CATALOGS_MADE: AtomicU32 = AtomicU32::new(0);

fn empty_catalog() -> Catalog {
    let contents = Contents {
        built: SystemTime::now(),
        apps: Vec::new(),
        today: Today::default(),
        aur: Vec::new(),
        popularity: Vec::new(),
    };
    let made = CATALOGS_MADE.fetch_add(1, Ordering::Relaxed);
    let path = env::temp_dir().join(format!(
        "smoothie-store-pages-{}-{made}.mcat",
        process::id()
    ));
    fs::write(&path, smoothie_store_catalog::write(&contents).unwrap()).unwrap();
    let catalog = Catalog::open(&path).unwrap();
    fs::remove_file(&path).unwrap();
    catalog
}

#[test]
fn a_package_from_smoothie_repo_says_smoothie_and_is_listed_as_an_extension() {
    let catalog = empty_catalog();
    let live = Live {
        packages: PackageDbs::of_descs(&[], &[("smoothie-ext-weather-1.0-1", WEATHER_DESC)]),
        ..Live::default()
    };
    let no_icons = env::temp_dir().join("smoothie-store-pages-no-icons");
    let icons = CachedIcons::scanned(&no_icons, &no_icons);
    let pages = Pages {
        catalog: &catalog,
        live: &live,
        icons: &icons,
        online: true,
        aur: None,
    };
    let page = pages.app_page("pkg:smoothie-ext-weather").unwrap();
    assert_eq!(page["button"]["subtitle"], "Smoothie");
    assert_eq!(page["extension"], true);
    let extensions = pages.extensions().unwrap();
    assert_eq!(extensions.len(), 1);
    assert_eq!(extensions[0]["id"], "pkg:smoothie-ext-weather");
    assert_eq!(extensions[0]["extension"], true);
    assert_eq!(extensions[0]["state"], "available");
}

#[test]
fn a_repo_package_says_when_it_was_built_and_one_without_a_date_says_nothing() {
    let catalog = empty_catalog();
    let dated = "%NAME%\nsmoothie-ext-clock\n\n%VERSION%\n1.0-1\n\n%BUILDDATE%\n1765022400\n\n";
    let live = Live {
        packages: PackageDbs::of_descs(
            &[],
            &[
                ("smoothie-ext-weather-1.0-1", WEATHER_DESC),
                ("smoothie-ext-clock-1.0-1", dated),
            ],
        ),
        ..Live::default()
    };
    let no_icons = env::temp_dir().join("smoothie-store-pages-no-icons");
    let icons = CachedIcons::scanned(&no_icons, &no_icons);
    let pages = Pages {
        catalog: &catalog,
        live: &live,
        icons: &icons,
        online: true,
        aur: None,
    };
    let updated = |id: &str| {
        pages.app_page(id).unwrap()["info"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["label"] == "Updated")
            .cloned()
    };
    let row = updated("pkg:smoothie-ext-clock").unwrap();
    assert!(row["value"].as_str().unwrap().starts_with("2025-12-0"));
    assert_eq!(row["date"], true);
    assert_eq!(updated("pkg:smoothie-ext-weather"), None);
}

#[test]
fn waiting_firmware_is_in_the_installed_summary_but_not_in_update_all() {
    let catalog = empty_catalog();
    let live = Live::default();
    let no_icons = env::temp_dir().join("smoothie-store-pages-no-icons");
    let icons = CachedIcons::scanned(&no_icons, &no_icons);
    let pages = Pages {
        catalog: &catalog,
        live: &live,
        icons: &icons,
        online: true,
        aur: None,
    };
    let firmware = FirmwareWaiting {
        count: 1,
        bytes: 18_000_000,
        restart: true,
        ..FirmwareWaiting::default()
    };
    let page = pages.installed(&firmware).unwrap();
    assert_eq!(page.state["summary"], "1 update · 18 MB · restart needed");
    assert_eq!(page.state["updates"]["count"], 0);
    let nothing = pages.installed(&FirmwareWaiting::default()).unwrap();
    assert_eq!(nothing.state["summary"], "Up to date");
}
