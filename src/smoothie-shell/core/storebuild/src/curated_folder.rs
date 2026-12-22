use std::fs;
use std::path::Path;
use std::path::PathBuf;

use anyhow::Context;

use crate::curated::Curated;
use crate::curated::CuratedTable;

const FILE_EXTENSION: &str = "toml";

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Origin {
    file: String,
    position: usize,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Origins {
    links: Vec<Origin>,
    lists: Vec<Origin>,
    variants: Vec<Origin>,
    apps: Vec<Origin>,
}

pub(crate) fn read(folder: &Path) -> anyhow::Result<Curated> {
    let files = toml_files(folder)?;
    anyhow::ensure!(
        !files.is_empty(),
        "{} holds no .{FILE_EXTENSION} files",
        folder.display()
    );
    let mut curated = Curated::default();
    for path in files {
        let part: Curated = fs::read_to_string(&path)
            .with_context(|| format!("reading {}", path.display()))?
            .parse()
            .with_context(|| format!("reading {}", path.display()))?;
        let file = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        curated.absorb(part, &file);
    }
    Ok(curated)
}

fn toml_files(folder: &Path) -> anyhow::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder).with_context(|| format!("reading {}", folder.display()))? {
        let path = entry
            .with_context(|| format!("reading {}", folder.display()))?
            .path();
        if path
            .extension()
            .is_some_and(|extension| extension == FILE_EXTENSION)
        {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

impl Curated {
    fn absorb(&mut self, part: Curated, file: &str) {
        joined(&mut self.links, &mut self.origins.links, part.links, file);
        joined(&mut self.lists, &mut self.origins.lists, part.lists, file);
        joined(
            &mut self.variants,
            &mut self.origins.variants,
            part.variants,
            file,
        );
        joined(&mut self.apps, &mut self.origins.apps, part.apps, file);
    }

    pub(crate) fn origin(&self, table: CuratedTable, position: usize) -> String {
        let origins = match table {
            CuratedTable::Link => &self.origins.links,
            CuratedTable::List => &self.origins.lists,
            CuratedTable::Variant => &self.origins.variants,
            CuratedTable::App => &self.origins.apps,
        };
        match origins.get(position) {
            Some(origin) => format!(
                "{} [[{}]] entry {}",
                origin.file,
                table.key(),
                origin.position
            ),
            None => format!("[[{}]] entry {position}", table.key()),
        }
    }
}

fn joined<T>(entries: &mut Vec<T>, origins: &mut Vec<Origin>, more: Vec<T>, file: &str) {
    origins.extend((0..more.len()).map(|position| Origin {
        file: file.to_string(),
        position,
    }));
    entries.extend(more);
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::process;

    use super::*;

    fn folder_with(test: &str, files: &[(&str, &str)]) -> PathBuf {
        let folder = env::temp_dir().join(format!(
            "smoothie-storebuild-curated-{}-{test}",
            process::id()
        ));
        fs::remove_dir_all(&folder).ok();
        fs::create_dir_all(&folder).expect("the folder is made");
        for (name, text) in files {
            fs::write(folder.join(name), text).expect("the file is written");
        }
        folder
    }

    #[test]
    fn every_file_joins_in_name_order_and_keeps_its_own_entry_numbers() {
        let folder = folder_with(
            "order",
            &[
                ("games.toml", "[[link]]\napp = \"g\"\npackage = \"g-bin\"\n"),
                (
                    "browsers.toml",
                    "[[link]]\napp = \"a\"\npackage = \"a-bin\"\n\n[[link]]\napp = \"b\"\npackage = \"b-bin\"\n",
                ),
                ("notes.txt", "not curated"),
            ],
        );
        let curated = read(&folder).expect("the folder is valid");
        let apps: Vec<&str> = curated.links.iter().map(|link| link.app.as_str()).collect();
        assert_eq!(apps, ["a", "b", "g"]);
        assert_eq!(
            curated.origin(CuratedTable::Link, 1),
            "browsers.toml [[link]] entry 1"
        );
        assert_eq!(
            curated.origin(CuratedTable::Link, 2),
            "games.toml [[link]] entry 0"
        );
    }

    #[test]
    fn a_bad_file_is_named_in_the_error() {
        let folder = folder_with("bad", &[("chat.toml", "[[link]]\napp = \"c\"\n")]);
        let error = read(&folder).expect_err("the link has no package");
        assert!(format!("{error:#}").contains("chat.toml"));
    }

    #[test]
    fn the_shipped_folder_reads_and_lists_the_claude_extension() {
        let shipped = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../../smoothie/.local/share/smoothie/store/curated");
        let curated = read(&shipped).expect("every shipped curated file is valid");
        let claude = curated
            .apps
            .iter()
            .find(|app| app.package == "smoothie-ext-claude")
            .expect("extensions.toml lists Claude");
        assert_eq!(claude.own.name.as_deref(), Some("Claude"));
        assert!(claude.own.categories.is_empty());
    }

    #[test]
    fn a_folder_without_curated_files_is_an_error() {
        let folder = folder_with("empty", &[]);
        assert!(read(&folder).is_err());
    }
}
