use std::str::FromStr;

use toml_edit::ArrayOfTables;
use toml_edit::DocumentMut;
use toml_edit::Item;
use toml_edit::Table;
use toml_edit::TomlError;

use crate::curated_folder::Origins;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum CuratedTable {
    Link,
    List,
    Variant,
    App,
}

impl CuratedTable {
    pub(crate) fn key(self) -> &'static str {
        match self {
            CuratedTable::Link => "link",
            CuratedTable::List => "list",
            CuratedTable::Variant => "variant",
            CuratedTable::App => "app",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct CuratedLink {
    pub(crate) app: String,
    pub(crate) package: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct CuratedList {
    pub(crate) title: String,
    pub(crate) apps: Vec<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum VariantPlace {
    Joins(String),
    Alone,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct CuratedVariant {
    pub(crate) package: String,
    pub(crate) place: VariantPlace,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct OwnText {
    pub(crate) name: Option<String>,
    pub(crate) summary: Option<String>,
    pub(crate) description: Vec<String>,
    pub(crate) developer: Option<String>,
    pub(crate) licence: Option<String>,
    pub(crate) homepage: Option<String>,
    pub(crate) categories: Vec<String>,
    pub(crate) keywords: Vec<String>,
    pub(crate) icon: Option<String>,
    pub(crate) screenshots: Vec<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct CuratedApp {
    pub(crate) app: String,
    pub(crate) package: String,
    pub(crate) from: Option<String>,
    pub(crate) own: OwnText,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Curated {
    pub(crate) links: Vec<CuratedLink>,
    pub(crate) lists: Vec<CuratedList>,
    pub(crate) variants: Vec<CuratedVariant>,
    pub(crate) apps: Vec<CuratedApp>,
    pub(crate) origins: Origins,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum CuratedError {
    #[error("the curated file is not TOML: {0}")]
    Toml(#[from] TomlError),
    #[error("`{0}` must be written as [[{0}]] entries")]
    NotEntries(&'static str),
    #[error("[[{table}]] entry {position} needs `{field}`")]
    Missing {
        table: &'static str,
        position: usize,
        field: &'static str,
    },
    #[error("[[variant]] entry {0} needs `app` or `alone = true`, not both")]
    VariantPlace(usize),
    #[error("[[app]] entry {0} needs `from`, or `name` and `summary`")]
    AppText(usize),
    #[error("[[{table}]] entry {position}: `{field}` must be a list of text")]
    NotTextList {
        table: &'static str,
        position: usize,
        field: &'static str,
    },
}

impl FromStr for Curated {
    type Err = CuratedError;

    fn from_str(text: &str) -> Result<Curated, CuratedError> {
        let document: DocumentMut = text.parse()?;
        let links = entries(&document, CuratedTable::Link)?
            .map(|(position, entry)| link(entry, position))
            .collect::<Result<_, CuratedError>>()?;
        let lists = entries(&document, CuratedTable::List)?
            .map(|(position, entry)| list(entry, position))
            .collect::<Result<_, CuratedError>>()?;
        let variants = entries(&document, CuratedTable::Variant)?
            .map(|(position, entry)| variant(entry, position))
            .collect::<Result<_, CuratedError>>()?;
        let apps = entries(&document, CuratedTable::App)?
            .map(|(position, entry)| app(entry, position))
            .collect::<Result<_, CuratedError>>()?;
        Ok(Curated {
            links,
            lists,
            variants,
            apps,
            origins: Origins::default(),
        })
    }
}

fn entries(
    document: &DocumentMut,
    table: CuratedTable,
) -> Result<impl Iterator<Item = (usize, &Table)>, CuratedError> {
    let found = match document.get(table.key()) {
        None => None,
        Some(item) => Some(
            item.as_array_of_tables()
                .ok_or(CuratedError::NotEntries(table.key()))?,
        ),
    };
    Ok(found.into_iter().flat_map(ArrayOfTables::iter).enumerate())
}

fn text_field(
    entry: &Table,
    table: CuratedTable,
    position: usize,
    field: &'static str,
) -> Result<String, CuratedError> {
    entry
        .get(field)
        .and_then(Item::as_str)
        .map(str::to_owned)
        .ok_or(CuratedError::Missing {
            table: table.key(),
            position,
            field,
        })
}

fn optional_text(entry: &Table, field: &str) -> Option<String> {
    entry.get(field).and_then(Item::as_str).map(str::to_owned)
}

fn text_list(
    entry: &Table,
    table: CuratedTable,
    position: usize,
    field: &'static str,
) -> Result<Vec<String>, CuratedError> {
    let Some(item) = entry.get(field) else {
        return Ok(Vec::new());
    };
    item.as_array()
        .and_then(|values| {
            values
                .iter()
                .map(|value| value.as_str().map(str::to_owned))
                .collect()
        })
        .ok_or(CuratedError::NotTextList {
            table: table.key(),
            position,
            field,
        })
}

fn app(entry: &Table, position: usize) -> Result<CuratedApp, CuratedError> {
    let list = |field| text_list(entry, CuratedTable::App, position, field);
    let own = OwnText {
        name: optional_text(entry, "name"),
        summary: optional_text(entry, "summary"),
        description: list("description")?,
        developer: optional_text(entry, "developer"),
        licence: optional_text(entry, "licence"),
        homepage: optional_text(entry, "homepage"),
        categories: list("categories")?,
        keywords: list("keywords")?,
        icon: optional_text(entry, "icon"),
        screenshots: list("screenshots")?,
    };
    let from = optional_text(entry, "from");
    if from.is_none() && (own.name.is_none() || own.summary.is_none()) {
        return Err(CuratedError::AppText(position));
    }
    Ok(CuratedApp {
        app: text_field(entry, CuratedTable::App, position, "app")?,
        package: text_field(entry, CuratedTable::App, position, "package")?,
        from,
        own,
    })
}

fn link(entry: &Table, position: usize) -> Result<CuratedLink, CuratedError> {
    Ok(CuratedLink {
        app: text_field(entry, CuratedTable::Link, position, "app")?,
        package: text_field(entry, CuratedTable::Link, position, "package")?,
    })
}

fn list(entry: &Table, position: usize) -> Result<CuratedList, CuratedError> {
    let apps = entry
        .get("apps")
        .and_then(Item::as_array)
        .and_then(|apps| {
            apps.iter()
                .map(|app| app.as_str().map(str::to_owned))
                .collect()
        })
        .ok_or(CuratedError::Missing {
            table: CuratedTable::List.key(),
            position,
            field: "apps",
        })?;
    Ok(CuratedList {
        title: text_field(entry, CuratedTable::List, position, "title")?,
        apps,
    })
}

fn variant(entry: &Table, position: usize) -> Result<CuratedVariant, CuratedError> {
    let app = entry.get("app").and_then(Item::as_str);
    let alone = entry.get("alone").and_then(Item::as_bool) == Some(true);
    let place = match (app, alone) {
        (Some(app), false) => VariantPlace::Joins(app.to_owned()),
        (None, true) => VariantPlace::Alone,
        _ => return Err(CuratedError::VariantPlace(position)),
    };
    Ok(CuratedVariant {
        package: text_field(entry, CuratedTable::Variant, position, "package")?,
        place,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_entry_reads_its_source_and_its_own_fields() {
        let curated: Curated = r#"
            [[app]]
            app = "net.example.Viewer"
            package = "viewer-bin"
            from = "https://example.net/viewer.metainfo.xml"
            summary = "Look at pictures"
            screenshots = ["https://example.net/one.png"]
        "#
        .parse()
        .expect("the entry is valid");
        let app = &curated.apps[0];
        assert_eq!(app.package, "viewer-bin");
        assert_eq!(
            app.from.as_deref(),
            Some("https://example.net/viewer.metainfo.xml")
        );
        assert_eq!(app.own.summary.as_deref(), Some("Look at pictures"));
        assert_eq!(app.own.name, None);
        assert_eq!(app.own.screenshots, ["https://example.net/one.png"]);
    }

    #[test]
    fn an_app_entry_without_a_source_needs_a_name_and_summary() {
        let missing = "[[app]]\napp = \"viewer\"\npackage = \"viewer-bin\"\nname = \"Viewer\"\n";
        assert!(matches!(
            missing.parse::<Curated>(),
            Err(CuratedError::AppText(0))
        ));
    }

    #[test]
    fn a_list_field_must_hold_text() {
        let wrong =
            "[[app]]\napp = \"v\"\npackage = \"v\"\nfrom = \"https://x\"\nscreenshots = [1]\n";
        assert!(matches!(
            wrong.parse::<Curated>(),
            Err(CuratedError::NotTextList {
                field: "screenshots",
                ..
            })
        ));
    }
}
