//! `[ui]`: how the interface looks (docs/tui-redesign.md §8.4), and the
//! change of one key in the user's configuration file, for the Settings
//! screen. A repository's own configuration cannot set `[ui]`.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::Path;
use toml_edit::{DocumentMut, Item, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UiTheme {
    #[default]
    Dark,
    Light,
    /// The terminal's own background and 16 colours.
    Terminal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    pub theme: UiTheme,
    /// Scroll with the mouse wheel. While it is on, most terminals select
    /// text only with Shift held.
    pub mouse: bool,
    pub animations: bool,
    /// Draw symbols, borders and the spinner in ASCII.
    pub ascii: bool,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            theme: UiTheme::Dark,
            mouse: false,
            animations: true,
            ascii: false,
        }
    }
}

/// Set `[section] key` in the configuration file at `path`, created when it
/// does not exist. The rest of the file, comments included, stays as it is.
/// A file that cannot be read as TOML is left alone.
pub fn set_key(path: &Path, section: &str, key: &str, value: Value) -> Result<()> {
    // A linked file (dotfiles) keeps its link.
    let path = &fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let before = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e).with_context(|| format!("Cannot read {}", path.display())),
    };
    let mut document: DocumentMut = before
        .parse()
        .with_context(|| format!("{} is not valid TOML", path.display()))?;
    let section_item = document
        .entry(section)
        .or_insert_with(|| Item::Table(toml_edit::Table::new()));
    let table = section_item
        .as_table_like_mut()
        .with_context(|| format!("[{section}] is not a table in {}", path.display()))?;
    match table.get_mut(key).and_then(Item::as_value_mut) {
        // The comment after the value stays.
        Some(current) => {
            let decor = current.decor().clone();
            *current = value;
            *current.decor_mut() = decor;
        }
        None => {
            table.insert(key, Item::Value(value));
        }
    }

    let after = document.to_string();
    if after == before {
        return Ok(());
    }
    let dir = path.parent().context("The file has no directory")?;
    fs::create_dir_all(dir).with_context(|| format!("Cannot create {}", dir.display()))?;
    let written = || -> std::io::Result<()> {
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        file.write_all(after.as_bytes())?;
        if let Ok(metadata) = fs::metadata(path) {
            file.as_file().set_permissions(metadata.permissions())?;
        }
        file.as_file().sync_all()?;
        file.persist(path)?;
        Ok(())
    };
    written().with_context(|| format!("Cannot write {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn at_50_changing_a_key_keeps_the_rest_of_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let text = "# mine\n[ui]\n# at night\ntheme = \"dark\" # or light\n\n[agent]\nmax_tool_rounds = 9 # enough\n";
        fs::write(&path, text).unwrap();
        set_key(&path, "ui", "theme", "light".into()).unwrap();
        set_key(&path, "ui", "mouse", true.into()).unwrap();
        set_key(&path, "tools", "profile", "core".into()).unwrap();
        let expected = "# mine\n[ui]\n# at night\ntheme = \"light\" # or light\nmouse = true\n\n[agent]\nmax_tool_rounds = 9 # enough\n\n[tools]\nprofile = \"core\"\n";
        assert_eq!(fs::read_to_string(&path).unwrap(), expected);
    }

    #[test]
    fn a_key_can_be_set_however_the_section_is_written() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        for text in ["ui = { mouse = false }\n", "ui.mouse = false\n", ""] {
            fs::write(&path, text).unwrap();
            set_key(&path, "ui", "mouse", true.into()).unwrap();
            let written = fs::read_to_string(&path).unwrap();
            let config: crate::config::Config = toml::from_str(&written).unwrap();
            assert!(config.ui.mouse, "{text:?} became {written:?}");
        }
    }

    #[test]
    fn an_invalid_file_is_left_alone_and_a_missing_one_is_made() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        for text in ["[ui\n", "ui = 3\n"] {
            fs::write(&path, text).unwrap();
            assert!(set_key(&path, "ui", "mouse", true.into()).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), text);
        }
        let new = dir.path().join("sub/config.toml");
        set_key(&new, "ui", "mouse", true.into()).unwrap();
        assert_eq!(fs::read_to_string(&new).unwrap(), "[ui]\nmouse = true\n");
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_file_keeps_its_link_and_its_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("dotfiles.toml");
        let path = dir.path().join("config.toml");
        fs::write(&real, "").unwrap();
        fs::set_permissions(&real, fs::Permissions::from_mode(0o640)).unwrap();
        std::os::unix::fs::symlink(&real, &path).unwrap();
        set_key(&path, "ui", "ascii", true.into()).unwrap();
        assert!(fs::symlink_metadata(&path).unwrap().is_symlink());
        assert!(fs::read_to_string(&real).unwrap().contains("ascii = true"));
        let mode = fs::metadata(&real).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o640);
    }
}
