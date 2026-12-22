use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::path::PathBuf;

const ENTRY_GROUP: &str = "[Desktop Entry]";
const IMAGE_EXTENSIONS: [&str; 3] = ["png", "xpm", "svg"];
const DEFAULT_DATA_DIRS: &str = "/usr/local/share:/usr/share";
const ANY_EXECUTE_BIT: u32 = 0o111;

#[derive(Default)]
struct Fields<'text> {
    kind: Option<&'text str>,
    hidden: bool,
    icon: Option<&'text str>,
    try_exec: Option<&'text str>,
    exec: Option<&'text str>,
}

#[must_use]
pub(crate) fn icon_of(
    ids: &[&str],
    data_dirs: &[PathBuf],
    program_dirs: &[PathBuf],
) -> Option<String> {
    ids.iter().find_map(|id| {
        let text = data_dirs
            .iter()
            .find_map(|dir| fs::read_to_string(dir.join("applications").join(id)).ok())?;
        entry_icon(&text, program_dirs)
    })
}

fn entry_icon(text: &str, program_dirs: &[PathBuf]) -> Option<String> {
    let fields = entry_fields(text);
    if fields.kind != Some("Application") || fields.hidden {
        return None;
    }
    let program = fields.try_exec.or_else(|| fields.exec.and_then(first_word));
    if let Some(program) = program
        && !installed(program, program_dirs)
    {
        return None;
    }
    fields.icon.map(icon_name)
}

fn entry_fields(text: &str) -> Fields<'_> {
    let mut fields = Fields::default();
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == ENTRY_GROUP;
            continue;
        }
        let Some((key, value)) = line.split_once('=').filter(|_| inside) else {
            continue;
        };
        let value = Some(value.trim()).filter(|value| !value.is_empty());
        match key.trim() {
            "Type" => fields.kind = value,
            "Hidden" => fields.hidden = value == Some("true"),
            "Icon" => fields.icon = value,
            "TryExec" => fields.try_exec = value,
            "Exec" => fields.exec = value,
            _ => {}
        }
    }
    fields
}

fn first_word(exec: &str) -> Option<&str> {
    match exec.strip_prefix('"') {
        Some(quoted) => quoted.split_once('"').map(|(word, _)| word),
        None => exec.split_whitespace().next(),
    }
}

fn installed(program: &str, program_dirs: &[PathBuf]) -> bool {
    let runnable = |path: &Path| {
        fs::metadata(path)
            .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & ANY_EXECUTE_BIT != 0)
    };
    if program.contains('/') {
        return runnable(Path::new(program));
    }
    program_dirs.iter().any(|dir| runnable(&dir.join(program)))
}

fn icon_name(icon: &str) -> String {
    if icon.starts_with('/') {
        return icon.to_string();
    }
    match icon.rsplit_once('.') {
        Some((stem, extension)) if IMAGE_EXTENSIONS.contains(&extension) => stem.to_string(),
        _ => icon.to_string(),
    }
}

#[must_use]
pub(crate) fn data_dirs(data_home: &Path, data_dirs: Option<&str>) -> Vec<PathBuf> {
    let listed = data_dirs
        .filter(|dirs| !dirs.is_empty())
        .unwrap_or(DEFAULT_DATA_DIRS);
    let mut dirs = vec![data_home.to_path_buf()];
    dirs.extend(
        listed
            .split(':')
            .filter(|dir| !dir.is_empty())
            .map(PathBuf::from),
    );
    dirs
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: &str = "[Desktop Entry]\nType=Application\n";

    fn icon(text: &str) -> Option<String> {
        entry_icon(&format!("{APP}{text}"), &[PathBuf::from("/usr/bin")])
    }

    #[test]
    fn the_icon_is_the_entry_groups_without_an_image_extension() {
        assert_eq!(
            icon("Name=Code\nIcon=vscode.png\n[Desktop Action new]\nIcon=x\n"),
            Some("vscode".into())
        );
        assert_eq!(icon("Icon=/opt/code.svg\n"), Some("/opt/code.svg".into()));
        assert_eq!(icon("Icon=code\nHidden=true\n"), None);
        assert_eq!(entry_icon("[Other]\nIcon=code\n", &[]), None);
        assert_eq!(entry_icon("[Desktop Entry]\nIcon=code\n", &[]), None);
    }

    #[test]
    fn an_entry_whose_program_is_gone_gives_no_icon() {
        assert_eq!(icon("Icon=code\nExec=sh %F\n"), Some("code".into()));
        assert_eq!(icon("Icon=code\nExec=/bin/sh %F\n"), Some("code".into()));
        assert_eq!(icon("Icon=code\nExec=no-such-program-here %F\n"), None);
        assert_eq!(
            icon("Icon=code\nExec=\"/bin/sh\" %F\n"),
            Some("code".into())
        );
        assert_eq!(
            first_word("\"/opt/VS Code/code\" %F"),
            Some("/opt/VS Code/code")
        );
        assert_eq!(
            icon("Icon=code\nTryExec=no-such-program-here\nExec=sh\n"),
            None
        );
    }
}
