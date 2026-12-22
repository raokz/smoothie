mod appstream;
mod aur_clone;
mod blurhash;
mod content;
mod curated;
mod curated_folder;
mod drivers;
mod hosted_shots;
mod linking;
mod logo_colour;
mod media;
mod output;
mod packages;
mod picture;
mod popularity;
mod today;
mod written_apps;

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;
use std::time::SystemTime;

use anyhow::Context;
use smoothie_fetch::http::Request;

use crate::appstream::Component;
use crate::content::AppContent;
use crate::content::Sources;
use crate::curated::Curated;
use crate::linking::Linked;
use crate::media::Media;
use crate::output::Run;
use crate::packages::AurPackage;
use crate::packages::Repo;
use crate::packages::RepoPackage;
use crate::today::History;
use crate::written_apps::Written;

const AGENT: &str = "smoothie-store-build/1";
const FLATHUB_APPSTREAM: &str = "https://dl.flathub.org/repo/appstream/x86_64/appstream.xml.gz";
const AUR_PACKAGES: &str = "https://aur.archlinux.org/packages-meta-ext-v1.json.gz";
const REPO_MIRROR: &str = "https://geo.mirror.pkgbuild.com";
const SMOOTHIE_REPO_DB: &str =
    "https://github.com/raokz/smoothie/releases/download/paquetes/smoothie.db";
const LOCAL_REPO_DB: &str = "SMOOTHIE_STORE_REPO_DB";
const ARCH_APPSTREAM_SOURCES: &str =
    "https://sources.archlinux.org/other/packages/archlinux-appstream-data";
const ARCH_APPSTREAM_PACKAGE: &str = "archlinux-appstream-data";
const ARCH_ICONS: &str = "icons-128x128.tar.gz";
const ARCH_ICON_SUFFIXES: [&str; 2] = [".jxl", ".png"];
const TODAY_STATE: &str = "today.tsv";
const INPUT_MAX_BYTES: u64 = 128 * 1024 * 1024;
const INPUT_MAX_TIME: Duration = Duration::from_mins(5);
const DRIVERS_MODE: &str = "drivers";
const USAGE: &str = "usage: smoothie-store-build CURATED_DIR OUT_DIR CACHE_DIR\n       \
                     smoothie-store-build drivers DRIVERS_TOML OUT_DIR [PUBLISHED_TOML]";

pub(crate) struct Inputs {
    pub(crate) flathub: Vec<Component>,
    pub(crate) arch: Vec<Component>,
    pub(crate) repo: Vec<RepoPackage>,
    pub(crate) aur: Vec<AurPackage>,
    pub(crate) curated: Curated,
    pub(crate) written: Vec<Written>,
}

impl Inputs {
    fn fetched(curated_path: &Path) -> anyhow::Result<Inputs> {
        let curated = curated_folder::read(curated_path)?;
        let mut repo = smoothie_packages()?;
        for repository in Repo::ALL {
            let url = format!("{REPO_MIRROR}/{0}/os/x86_64/{0}.db", repository.name());
            let packages = packages::repo_packages(&fetched(&url)?)
                .with_context(|| format!("reading {url}"))?;
            repo.extend(packages);
        }
        let version = arch_appstream_version(&repo)?;
        let mut arch = Vec::new();
        for repository in Repo::ALL {
            let url = format!(
                "{ARCH_APPSTREAM_SOURCES}/{version}/{}/Components-x86_64.xml.gz",
                repository.name()
            );
            let apps = appstream::desktop_apps(&fetched(&url)?)
                .with_context(|| format!("reading {url}"))?;
            arch.extend(apps);
        }
        let flathub = appstream::desktop_apps(&fetched(FLATHUB_APPSTREAM)?)
            .with_context(|| format!("reading {FLATHUB_APPSTREAM}"))?;
        let aur = packages::aur_packages(&fetched(AUR_PACKAGES)?)
            .with_context(|| format!("reading {AUR_PACKAGES}"))?;
        let written = written_apps::written_apps(&curated.apps);
        Ok(Inputs {
            flathub,
            arch,
            repo,
            aur,
            curated,
            written,
        })
    }
}

fn smoothie_packages() -> anyhow::Result<Vec<RepoPackage>> {
    let Some(path) = env::var_os(LOCAL_REPO_DB).map(PathBuf::from) else {
        return packages::repo_packages(&fetched(SMOOTHIE_REPO_DB)?)
            .with_context(|| format!("reading {SMOOTHIE_REPO_DB}"));
    };
    let list = fs::read(&path).with_context(|| format!("opening {}", path.display()))?;
    packages::repo_packages(&list).with_context(|| format!("reading {}", path.display()))
}

fn fetched(url: &str) -> anyhow::Result<Vec<u8>> {
    Request::new(url, AGENT)
        .https_only()
        .within(INPUT_MAX_TIME)
        .up_to(INPUT_MAX_BYTES)
        .get()
        .with_context(|| format!("downloading {url}"))
}

fn arch_appstream_version(repo: &[RepoPackage]) -> anyhow::Result<&str> {
    let package = repo
        .iter()
        .find(|package| package.name == ARCH_APPSTREAM_PACKAGE)
        .with_context(|| format!("no {ARCH_APPSTREAM_PACKAGE} in the repos"))?;
    let (version, _release) = package.version.rsplit_once('-').with_context(|| {
        format!(
            "{ARCH_APPSTREAM_PACKAGE} {} has no release",
            package.version
        )
    })?;
    Ok(version)
}

fn report(linked: &Linked<'_>, curated: &Curated) {
    let mut by_kind: BTreeMap<String, usize> = BTreeMap::new();
    for app in &linked.apps {
        let kind = format!("{:?} by {:?}", app.package.source(), app.link);
        *by_kind.entry(kind).or_default() += 1;
    }
    for (kind, count) in by_kind {
        log::info!("{count} apps: {kind}");
    }
    let full_pages = linked.apps.iter().filter(|app| app.full_page).count();
    let grouped = linked
        .apps
        .iter()
        .filter(|app| !app.variants.is_empty())
        .count();
    let fixed = linked
        .apps
        .iter()
        .filter(|app| !app.variant_fixes.is_empty())
        .count();
    log::info!("{full_pages} full pages, {grouped} apps with variants, {fixed} with variant fixes");
    for line in &linked.broken {
        log::warn!(
            "curated {}: {:?}",
            curated.origin(line.table, line.position),
            line.reason
        );
    }
}

fn arch_icons(repo: &[RepoPackage]) -> anyhow::Result<BTreeMap<String, Vec<u8>>> {
    let version = arch_appstream_version(repo)?;
    let mut icons = BTreeMap::new();
    for repository in Repo::ALL {
        let url = format!(
            "{ARCH_APPSTREAM_SOURCES}/{version}/{}/{ARCH_ICONS}",
            repository.name()
        );
        let archive = match fetched(&url) {
            Ok(archive) => archive,
            Err(error) => {
                log::warn!("no Arch icons for {}: {error:#}", repository.name());
                continue;
            }
        };
        let wanted = |path: &str| {
            ARCH_ICON_SUFFIXES
                .iter()
                .any(|suffix| path.ends_with(suffix))
        };
        packages::tar_files(&archive, wanted, |path, body| {
            let name = path.rsplit('/').next().unwrap_or(path);
            icons.insert(name.to_owned(), body);
            Ok(())
        })
        .with_context(|| format!("reading {url}"))?;
    }
    Ok(icons)
}

fn main() -> anyhow::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let arguments: Vec<PathBuf> = env::args_os().skip(1).map(PathBuf::from).collect();
    match arguments.as_slice() {
        [mode, source, out] if mode.as_os_str() == DRIVERS_MODE => {
            drivers::published(source, out, None)
        }
        [mode, source, out, published] if mode.as_os_str() == DRIVERS_MODE => {
            drivers::published(source, out, Some(published.as_path()))
        }
        [curated_path, out, cache] => catalog_built(curated_path, out, cache),
        _ => anyhow::bail!(USAGE),
    }
}

fn catalog_built(curated_path: &Path, out: &Path, cache: &Path) -> anyhow::Result<()> {
    let now = SystemTime::now();
    let inputs = Inputs::fetched(curated_path)?;
    let popularity = popularity::pkgstats()?;
    let arch_icons = arch_icons(&inputs.repo)?;
    let linked = linking::linked_apps(&inputs, now);
    report(&linked, &inputs.curated);
    let Linked { apps, broken } = linked;
    fs::create_dir_all(cache).with_context(|| format!("creating {}", cache.display()))?;
    let snapshots = aur_clone::snapshots(cache, &apps);
    let sources = Sources {
        snapshots: &snapshots,
        popularity: &popularity,
    };
    let mut drafts: Vec<AppContent<'_>> = apps
        .into_iter()
        .filter_map(|app| content::drafted(app, &sources))
        .collect();
    output::sort_by_id(&mut drafts);
    let mut media = Media::load(cache);
    let gone = media.fill(&mut drafts, &arch_icons)?;
    media.save(&drafts)?;
    let state = cache.join(TODAY_STATE);
    let mut history: History = fs::read_to_string(&state)
        .unwrap_or_default()
        .parse()
        .unwrap_or_default();
    let run = Run {
        inputs: &inputs,
        popularity: &popularity,
        now,
        out,
    };
    output::catalog_written(&run, &drafts, &mut history)?;
    media.publish(&drafts, out)?;
    output::report_written(&run, &broken, &gone, &drafts)?;
    fs::write(&state, history.to_string())
        .with_context(|| format!("writing {}", state.display()))?;
    Ok(())
}
