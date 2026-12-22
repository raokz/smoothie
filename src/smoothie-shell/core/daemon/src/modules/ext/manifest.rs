use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use smoothie_core_proto::Kind;
use thiserror::Error;
use toml_edit::{DocumentMut, Item, TableLike};

use crate::hooks::{HOOK_POINTS, Narrowing};
use crate::modules::bar::{At, Run, Spot};
use crate::util::xdg;

pub(super) const FILE: &str = "manifest.toml";
const EXTENSIONS: &str = "extensions";
const HOME_PREFIX: &str = "~/";
pub(super) const EXTENSION_NAMESPACE: &str = "ext.";
const QML: &str = ".qml";
const REFUSED_PREFIXES: [&str; 1] = [EXTENSION_NAMESPACE];
const REFUSED_COMMANDS: [&str; 1] = ["activity.feature"];

#[derive(Debug, Error)]
pub(super) enum ManifestError {
    #[error("{}: {source}", path.display())]
    Unreadable { path: PathBuf, source: io::Error },
    #[error("{} isn't TOML: {source}", path.display())]
    Broken {
        path: PathBuf,
        source: toml_edit::TomlError,
    },
    #[error("{}: {why}", path.display())]
    Invalid { path: PathBuf, why: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Wake {
    Triggers,
    WhileOn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Layer {
    Bar(Spot),
    Panel,
    Card,
}

impl Layer {
    #[must_use]
    pub(super) fn word(self) -> &'static str {
        match self {
            Layer::Bar(_) => "bar",
            Layer::Panel => "panel",
            Layer::Card => "card",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Part {
    pub name: String,
    pub file: PathBuf,
    pub layer: Layer,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Manifest {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub wake: Wake,
    pub triggers: Vec<PathBuf>,
    pub topics: BTreeMap<String, Kind>,
    pub commands: BTreeSet<String>,
    pub uses: BTreeSet<String>,
    pub follows: BTreeSet<String>,
    pub hooks: BTreeMap<String, Narrowing>,
    pub parts: Vec<Part>,
}

impl Manifest {
    #[must_use]
    pub(super) fn topic(&self, name: &str) -> String {
        format!("{EXTENSION_NAMESPACE}{}.{name}", self.id)
    }

    #[must_use]
    pub(super) fn surface(&self) -> String {
        format!("{EXTENSION_NAMESPACE}{}", self.id)
    }

    #[must_use]
    pub(super) fn package(&self) -> String {
        smoothie_ext::util::package_of(&self.id)
    }

    #[must_use]
    pub(super) fn part_surface(&self, part: &Part) -> String {
        match part.layer {
            Layer::Bar(_) => self.surface(),
            Layer::Panel | Layer::Card => self.topic(&part.name),
        }
    }

    #[must_use]
    pub(super) fn bar(&self) -> Option<Spot> {
        self.parts.iter().find_map(|part| match part.layer {
            Layer::Bar(spot) => Some(spot),
            Layer::Panel | Layer::Card => None,
        })
    }
}

#[must_use]
pub(super) fn folder() -> PathBuf {
    smoothie_prefix::share().join(EXTENSIONS)
}

pub(super) fn read_installed(folder: &Path) -> Vec<Manifest> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Vec::new(),
        Err(error) => {
            log::warn!("reading {}: {error}", folder.display());
            return Vec::new();
        }
    };
    let mut installed: Vec<Manifest> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let id = entry.file_name().into_string().ok()?;
            match read(&entry.path().join(FILE), &id) {
                Ok(manifest) => Some(manifest),
                Err(error) => {
                    log::warn!("extension {id} left out: {error}");
                    None
                }
            }
        })
        .collect();
    installed.sort_by(|a, b| a.id.cmp(&b.id));
    installed
}

pub(super) fn read(path: &Path, id: &str) -> Result<Manifest, ManifestError> {
    let text = fs::read_to_string(path).map_err(|source| ManifestError::Unreadable {
        path: path.to_path_buf(),
        source,
    })?;
    let document: DocumentMut = text.parse().map_err(|source| ManifestError::Broken {
        path: path.to_path_buf(),
        source,
    })?;
    let folder = path.parent().unwrap_or(Path::new("/"));
    parse(&document, id, folder).map_err(|why| ManifestError::Invalid {
        path: path.to_path_buf(),
        why,
    })
}

fn parse(document: &DocumentMut, id: &str, folder: &Path) -> Result<Manifest, String> {
    if !is_name(id, '-') {
        return Err(format!("{id:?} is no extension id (a-z, 0-9 and -)"));
    }
    let wake = match document.get("wake").and_then(Item::as_str) {
        Some("triggers") => Wake::Triggers,
        Some("while-on") => Wake::WhileOn,
        other => {
            return Err(format!(
                "wake is {other:?}, not \"triggers\" or \"while-on\""
            ));
        }
    };
    let triggers = trigger_paths(document)?;
    if wake == Wake::Triggers && triggers.is_empty() {
        return Err("wakes on triggers but names none".into());
    }
    let uses = table_like(document.get("uses"), "uses")?;
    let hooks = hooks(table_like(document.get("hooks"), "hooks")?)?;
    if wake == Wake::Triggers && !hooks.is_empty() {
        return Err(
            "has hooks, which only a program running all along can answer: wake = \"while-on\""
                .into(),
        );
    }
    Ok(Manifest {
        id: id.to_string(),
        name: match text_field(document, "name")? {
            name if name.is_empty() => id.to_string(),
            name => name,
        },
        summary: text_field(document, "summary")?,
        wake,
        triggers,
        topics: topics(table_like(document.get("topics"), "topics")?)?,
        commands: own_commands(document)?,
        uses: used_commands(uses)?,
        follows: followed_topics(uses)?,
        hooks,
        parts: parts(document.get("ui"), folder)?,
    })
}

fn text_field(document: &DocumentMut, key: &str) -> Result<String, String> {
    match document.get(key) {
        None => Ok(String::new()),
        Some(item) => item
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| format!("{key} must be text")),
    }
}

fn parts(ui: Option<&Item>, folder: &Path) -> Result<Vec<Part>, String> {
    let Some(ui) = ui else {
        return Ok(Vec::new());
    };
    let mut parts = Vec::new();
    for table in list_of_tables(ui, "ui must be a list of tables")? {
        let part = part(table, folder)?;
        if parts.iter().any(|seen: &Part| seen.name == part.name) {
            return Err(format!("two ui parts are named {}", part.name));
        }
        parts.push(part);
    }
    if parts
        .iter()
        .filter(|part| matches!(part.layer, Layer::Bar(_)))
        .count()
        > 1
    {
        return Err("more than one ui part is on the bar".into());
    }
    Ok(parts)
}

fn part(table: &dyn TableLike, folder: &Path) -> Result<Part, String> {
    let name = table.get("name").and_then(Item::as_str).unwrap_or_default();
    if !is_name(name, '_') {
        return Err(format!("ui part name {name:?} is no name (a-z, 0-9 and _)"));
    }
    let field = |key: &str| format!("ui {name}'s {key}");
    let layer = match table.get("layer").and_then(Item::as_str) {
        Some("bar") => {
            let run = match table.get("run") {
                None => Run::Start,
                Some(word) => word.as_str().and_then(Run::from_word).ok_or_else(|| {
                    format!(
                        "{} is {word}, not \"{}\" or \"{}\"",
                        field("run"),
                        Run::Start.word(),
                        Run::End.word()
                    )
                })?,
            };
            let at = match table.get("at") {
                None => At::Last,
                Some(word) => word.as_str().and_then(At::from_word).ok_or_else(|| {
                    format!(
                        "{} is {word}, not \"{}\" or \"{}\"",
                        field("at"),
                        At::First.word(),
                        At::Last.word()
                    )
                })?,
            };
            Layer::Bar(Spot { run, at })
        }
        Some("panel") => Layer::Panel,
        Some("card") => Layer::Card,
        other => {
            return Err(format!(
                "{} is {other:?}, not \"bar\", \"panel\" or \"card\"",
                field("layer")
            ));
        }
    };
    Ok(Part {
        name: name.to_string(),
        file: qml_file(table.get("file"), &field("file"), folder)?,
        layer,
    })
}

fn qml_file(name: Option<&Item>, field: &str, folder: &Path) -> Result<PathBuf, String> {
    let name = name.and_then(Item::as_str).unwrap_or_default();
    let stem = name.strip_suffix(QML).unwrap_or_default();
    let plain = stem.starts_with(|first: char| first.is_ascii_alphabetic())
        && stem
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if !plain {
        return Err(format!(
            "{field} is {name:?}, not a .qml file in the manifest's folder (A-Z, a-z, 0-9, _ and -)"
        ));
    }
    Ok(folder.join(name))
}

fn trigger_paths(document: &DocumentMut) -> Result<Vec<PathBuf>, String> {
    let Some(triggers) = document.get("trigger") else {
        return Ok(Vec::new());
    };
    list_of_tables(triggers, "trigger must be a list of tables")?
        .into_iter()
        .map(|trigger| {
            let path = trigger
                .get("path")
                .and_then(Item::as_str)
                .ok_or("a trigger has no path")?;
            watched_path(path)
        })
        .collect()
}

fn list_of_tables<'item>(
    item: &'item Item,
    not_tables: &str,
) -> Result<Vec<&'item dyn TableLike>, String> {
    if let Some(tables) = item.as_array_of_tables() {
        return Ok(tables.iter().map(|table| table as &dyn TableLike).collect());
    }
    item.as_array()
        .ok_or(not_tables)?
        .iter()
        .map(|value| {
            value
                .as_inline_table()
                .map(|table| table as &dyn TableLike)
                .ok_or_else(|| not_tables.to_string())
        })
        .collect()
}

fn watched_path(path: &str) -> Result<PathBuf, String> {
    if let Some(below_home) = path.strip_prefix(HOME_PREFIX) {
        return Ok(xdg::home().join(below_home));
    }
    if Path::new(path).is_absolute() {
        return Ok(PathBuf::from(path));
    }
    Err(format!(
        "trigger path {path:?} is neither ~/... nor absolute"
    ))
}

fn table_like<'item>(
    item: Option<&'item Item>,
    field: &str,
) -> Result<Option<&'item dyn TableLike>, String> {
    item.map(|item| {
        item.as_table_like()
            .ok_or_else(|| format!("{field} must be a table"))
    })
    .transpose()
}

fn topics(table: Option<&dyn TableLike>) -> Result<BTreeMap<String, Kind>, String> {
    let Some(table) = table else {
        return Ok(BTreeMap::new());
    };
    table
        .iter()
        .map(|(name, kind)| {
            if !is_name(name, '_') {
                return Err(format!("topic {name:?} is no name (a-z, 0-9 and _)"));
            }
            let kind = match kind.as_str() {
                Some("state") => Kind::State,
                Some("list") => Kind::List,
                other => return Err(format!("topic {name} is {other:?}, not state or list")),
            };
            Ok((name.to_string(), kind))
        })
        .collect()
}

fn own_commands(document: &DocumentMut) -> Result<BTreeSet<String>, String> {
    let names = strings(document.get("commands"), "commands")?;
    if let Some(bad) = names.iter().find(|name| !is_name(name, '_')) {
        return Err(format!("command {bad:?} is no name (a-z, 0-9 and _)"));
    }
    Ok(names)
}

fn used_commands(uses: Option<&dyn TableLike>) -> Result<BTreeSet<String>, String> {
    let names = strings(uses.and_then(|uses| uses.get("commands")), "uses.commands")?;
    if let Some(bad) = names
        .iter()
        .find(|name| is_refused_use(name) || !name.contains('.'))
    {
        return Err(format!("{bad:?} is no core command an extension may use"));
    }
    Ok(names)
}

#[must_use]
fn is_refused_use(command: &str) -> bool {
    REFUSED_COMMANDS.contains(&command)
        || REFUSED_PREFIXES
            .iter()
            .any(|prefix| command.starts_with(prefix))
}

fn followed_topics(uses: Option<&dyn TableLike>) -> Result<BTreeSet<String>, String> {
    let names = strings(uses.and_then(|uses| uses.get("topics")), "uses.topics")?;
    if let Some(bad) = names.iter().find(|name| {
        name.is_empty() || *name == super::TOPIC || name.starts_with(EXTENSION_NAMESPACE)
    }) {
        return Err(format!("{bad:?} is no core topic an extension may follow"));
    }
    Ok(names)
}

fn hooks(table: Option<&dyn TableLike>) -> Result<BTreeMap<String, Narrowing>, String> {
    let Some(table) = table else {
        return Ok(BTreeMap::new());
    };
    table
        .iter()
        .map(|(name, narrowing)| {
            let point = HOOK_POINTS
                .iter()
                .find(|point| point.name == name)
                .ok_or_else(|| format!("core has no hook {name}"))?;
            let narrowing = narrowing
                .as_table_like()
                .ok_or_else(|| format!("hooks.{name} must be a table"))?;
            let narrowed = point
                .narrowed_by
                .iter()
                .map(|key| {
                    let field = format!("hooks.{name}.{key}");
                    let values = strings(narrowing.get(key), &field)?;
                    if values.is_empty() {
                        return Err(format!("{field} must name at least one"));
                    }
                    Ok(((*key).to_string(), values.into_iter().collect()))
                })
                .collect::<Result<Narrowing, String>>()?;
            if let Some((extra, _)) = narrowing
                .iter()
                .find(|(key, _)| !point.narrowed_by.contains(key))
            {
                return Err(format!("hooks.{name} has no {extra}"));
            }
            Ok((name.to_string(), narrowed))
        })
        .collect()
}

fn strings(item: Option<&Item>, field: &str) -> Result<BTreeSet<String>, String> {
    let Some(item) = item else {
        return Ok(BTreeSet::new());
    };
    let array = item
        .as_array()
        .ok_or_else(|| format!("{field} must be a list of names"))?;
    array
        .iter()
        .map(|value| {
            value
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| format!("{field} must be a list of names"))
        })
        .collect()
}

fn is_name(text: &str, separator: char) -> bool {
    text.starts_with(|first: char| first.is_ascii_lowercase())
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == separator)
}
