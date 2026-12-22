use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::sync::mpsc::Receiver;
use std::sync::mpsc::Sender;
use std::thread;

use smoothie_store_catalog::AppIndex;
use smoothie_store_catalog::Catalog;
use smoothie_store_catalog::CatalogError;
use smoothie_store_catalog::Popularity;
use smoothie_textmatch::Letters;
use smoothie_textmatch::Text;
use smoothie_textmatch::Typos;

use crate::live::Live;

pub(crate) const MAX_APPS: usize = 60;
pub(crate) const MAX_PACKAGES: usize = 60;
const CHECK_SUPERSEDED_EVERY: usize = 512;

pub(crate) struct Query {
    pub(crate) generation: u64,
    pub(crate) text: String,
    pub(crate) catalog: Arc<Catalog>,
    pub(crate) live: Arc<Live>,
}

pub(crate) struct Found {
    pub(crate) generation: u64,
    pub(crate) text: String,
    pub(crate) apps: Vec<AppIndex>,
    pub(crate) packages: Vec<String>,
    pub(crate) packages_first: bool,
    pub(crate) more: bool,
}

pub(crate) struct Searcher {
    queries: Sender<Query>,
    latest: Arc<AtomicU64>,
}

struct Hit<T> {
    score: f64,
    popularity: Popularity,
    item: T,
}

impl Searcher {
    pub(crate) fn started(found: impl Fn(Found) + Send + 'static) -> Searcher {
        let (queries, asked) = mpsc::channel();
        let latest = Arc::new(AtomicU64::new(0));
        let watched = Arc::clone(&latest);
        thread::Builder::new()
            .name("search".to_string())
            .spawn(move || answer_until_dropped(&asked, &watched, &found))
            .expect("the process can start one search thread");
        Searcher { queries, latest }
    }

    pub(crate) fn ask(&self, query: Query) {
        self.latest.store(query.generation, Ordering::Relaxed);
        self.queries
            .send(query)
            .expect("the search thread runs until its Searcher drops");
    }
}

fn answer_until_dropped(asked: &Receiver<Query>, latest: &AtomicU64, found: &impl Fn(Found)) {
    while let Ok(mut query) = asked.recv() {
        while let Ok(newer) = asked.try_recv() {
            query = newer;
        }
        match searched(&query, latest) {
            Ok(Some(result)) => found(result),
            Ok(None) => {}
            Err(error) => log::warn!("searching for {:?}: {error}", query.text),
        }
    }
}

fn searched(query: &Query, latest: &AtomicU64) -> Result<Option<Found>, CatalogError> {
    let words: Vec<String> = smoothie_textmatch::split(&smoothie_textmatch::lower(&query.text))
        .into_iter()
        .map(String::from)
        .collect();
    let superseded = || latest.load(Ordering::Relaxed) != query.generation;
    let Some(mut apps) = app_hits(&query.catalog, &words, &superseded)? else {
        return Ok(None);
    };
    let mut app_packages = HashSet::new();
    for hit in &apps {
        app_packages.insert(query.catalog.app(hit.item)?.package);
    }
    let Some(mut packages) = package_hits(query, &words, &app_packages, &superseded)? else {
        return Ok(None);
    };
    let more = apps.len() > MAX_APPS || packages.len() > MAX_PACKAGES;
    let packages_first = top_score(&packages) > top_score(&apps);
    ranked(&mut apps, MAX_APPS);
    ranked(&mut packages, MAX_PACKAGES);
    Ok(Some(Found {
        generation: query.generation,
        text: query.text.clone(),
        apps: apps.into_iter().map(|hit| hit.item).collect(),
        packages: packages
            .into_iter()
            .map(|hit| hit.item.to_string())
            .collect(),
        packages_first,
        more,
    }))
}

fn app_hits(
    catalog: &Catalog,
    words: &[String],
    superseded: &impl Fn() -> bool,
) -> Result<Option<Vec<Hit<AppIndex>>>, CatalogError> {
    let mut hits = Vec::new();
    for (scanned, index) in catalog.app_indexes().enumerate() {
        if scanned % CHECK_SUPERSEDED_EVERY == 0 && superseded() {
            return Ok(None);
        }
        let app = catalog.app(index)?;
        let by_text = score_of(words, catalog.search_text(index)?);
        let by_package = score_of(words, app.package);
        let Some(score) = by_text.into_iter().chain(by_package).reduce(f64::max) else {
            continue;
        };
        hits.push(Hit {
            score,
            popularity: app.popularity,
            item: index,
        });
    }
    Ok(Some(hits))
}

fn package_hits<'query>(
    query: &'query Query,
    words: &[String],
    app_packages: &HashSet<&str>,
    superseded: &impl Fn() -> bool,
) -> Result<Option<Vec<Hit<&'query str>>>, CatalogError> {
    let mut hits = Vec::new();
    for (scanned, package) in query.catalog.aur_packages().enumerate() {
        if scanned % CHECK_SUPERSEDED_EVERY == 0 && superseded() {
            return Ok(None);
        }
        let package = package?;
        if app_packages.contains(package.name) {
            continue;
        }
        let Some(score) = score_of(words, package.name) else {
            continue;
        };
        hits.push(Hit {
            score,
            popularity: package.popularity,
            item: package.name,
        });
    }
    for (scanned, package) in query.live.packages.all_available().enumerate() {
        if scanned % CHECK_SUPERSEDED_EVERY == 0 && superseded() {
            return Ok(None);
        }
        if app_packages.contains(package.name) {
            continue;
        }
        let Some(score) = score_of(words, package.name) else {
            continue;
        };
        hits.push(Hit {
            score,
            popularity: query.catalog.popularity(package.name)?.unwrap_or_default(),
            item: package.name,
        });
    }
    Ok(Some(hits))
}

fn score_of(words: &[String], text: &str) -> Option<f64> {
    let fields = [(Text::new(text), 1.0)];
    smoothie_textmatch::best(words, &fields, Letters::Adjacent, Typos::Forgiven)
}

fn top_score<T>(hits: &[Hit<T>]) -> f64 {
    hits.iter().map(|hit| hit.score).fold(f64::MIN, f64::max)
}

fn ranked<T>(hits: &mut Vec<Hit<T>>, keep: usize) {
    hits.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then(b.popularity.cmp(&a.popularity))
    });
    hits.truncate(keep);
}
