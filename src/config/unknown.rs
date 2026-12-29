//! Settings of the config files that Crustly does not know.
//!
//! They were dropped without a word, so a provider under a misspelt section
//! looked like a file that was never read (issue #154).

use super::Config;
use serde_ignored::Path as Key;
use std::path::PathBuf;

/// Beyond this many, the rest is only counted.
const MOST_SHOWN: usize = 10;

/// What `[providers.<built-in>]` takes when it is a `ProviderConfig`. Serde
/// does not say which keys a struct with a flattened field left aside.
const PROVIDER_KEYS: &[&str] = &[
    "enabled",
    "api_key",
    "base_url",
    "default_model",
    "vision",
    "image_tokens",
];
const PROVIDER_SECTIONS: &[&str] = &[
    "anthropic",
    "openai",
    "gemini",
    "bedrock",
    "azure",
    "vertex",
];

/// What `[providers.openai_compatible.<name>]` takes.
const INSTANCE_KEYS: &[&str] = &[
    "enabled",
    "endpoint",
    "base_url",
    "default_model",
    "api_key",
    "api_key_env",
    "context_window",
    "discover",
    "local",
    "vision",
    "image_tokens",
    "timeouts",
];

/// Build the config of the `merged` files, with a warning for each setting
/// that has no meaning. `layers` are the files, the last one wins.
pub(super) fn read(
    merged: toml::Table,
    layers: &[(PathBuf, toml::Table)],
) -> Result<(Config, Vec<String>), toml::de::Error> {
    let mut unknown = in_providers(&merged);
    let config = serde_ignored::deserialize(toml::Value::Table(merged.clone()), |key| {
        unknown.push(segments(&key))
    })?;

    let more = unknown.len().saturating_sub(MOST_SHOWN);
    let mut warnings: Vec<String> = unknown
        .iter()
        .take(MOST_SHOWN)
        .map(|key| {
            let file = layers.iter().rev().find(|(_, layer)| sets(layer, key));
            let file = file.map_or(String::new(), |(path, _)| format!("{}: ", path.display()));
            // The name comes from a file, maybe a repository's.
            let name = key.join(".").escape_debug().to_string();
            let hint = hint(key, &merged).map_or(String::new(), |hint| format!("; {hint}"));
            format!("{file}`{name}` is not a setting of Crustly, it is ignored{hint}")
        })
        .collect();
    if more > 0 {
        warnings.push(format!("{more} more unknown settings are ignored"));
    }
    Ok((config, warnings))
}

fn in_providers(merged: &toml::Table) -> Vec<Vec<String>> {
    let mut unknown = Vec::new();
    let mut check = |section: &[&str], value: Option<&toml::Value>, known: &[&str]| {
        for key in value.and_then(|v| v.as_table()).into_iter().flatten() {
            if !known.contains(&key.0.as_str()) {
                let path = section.iter().copied().chain([key.0.as_str()]);
                unknown.push(path.map(String::from).collect());
            }
        }
    };
    let Some(providers) = merged.get("providers").and_then(|p| p.as_table()) else {
        return unknown;
    };
    for name in PROVIDER_SECTIONS {
        check(&["providers", name], providers.get(*name), PROVIDER_KEYS);
    }
    let instances = providers.get("openai_compatible");
    for (name, instance) in instances.and_then(|i| i.as_table()).into_iter().flatten() {
        let section = ["providers", "openai_compatible", name];
        check(&section, Some(instance), INSTANCE_KEYS);
    }
    unknown
}

fn segments(key: &Key<'_>) -> Vec<String> {
    let (parent, name) = match key {
        Key::Root => return Vec::new(),
        Key::Map { parent, key } => (parent, Some(key.clone())),
        Key::Seq { parent, index } => (parent, Some(index.to_string())),
        Key::Some { parent } | Key::NewtypeStruct { parent } | Key::NewtypeVariant { parent } => {
            (parent, None)
        }
    };
    let mut path = segments(parent);
    path.extend(name);
    path
}

fn lookup<'a>(table: &'a toml::Table, key: &[String]) -> Option<&'a toml::Value> {
    let (first, rest) = key.split_first()?;
    rest.iter()
        .try_fold(table.get(first)?, |value, name| match value.as_array() {
            Some(items) => items.get(name.parse::<usize>().ok()?),
            None => value.get(name),
        })
}

fn sets(layer: &toml::Table, key: &[String]) -> bool {
    lookup(layer, key).is_some()
}

/// What was probably meant, for the ways to write a provider.
fn hint(key: &[String], merged: &toml::Table) -> Option<String> {
    let names: Vec<&str> = key.iter().map(String::as_str).collect();
    match names.as_slice() {
        ["provider"] => Some("did you mean `providers`?".into()),
        ["openai_compatible" | "openai-compatible"] | ["providers", "openai-compatible"] => {
            Some("did you mean `providers.openai_compatible`?".into())
        }
        ["providers", name] => {
            let section = lookup(merged, key)?.as_table()?;
            let server = ["endpoint", "base_url", "url", "host"];
            server.iter().any(|k| section.contains_key(*k)).then(|| {
                let name = name.escape_debug();
                format!("a server of your own goes in [providers.openai_compatible.{name}]")
            })
        }
        ["providers", rest @ .., name] => {
            let address = if rest.len() == 1 {
                "base_url"
            } else {
                "endpoint"
            };
            match *name {
                "endpoint" | "url" | "host" | "api_base" | "base-url" => {
                    Some(format!("did you mean `{address}`?"))
                }
                "model" | "default-model" => Some("did you mean `default_model`?".into()),
                "key" | "api-key" => Some("did you mean `api_key`?".into()),
                _ => None,
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::{INSTANCE_KEYS, PROVIDER_KEYS};

    fn warnings(text: &str) -> Vec<String> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("c.toml");
        std::fs::write(&path, text).unwrap();
        Config::from_layers(&[path]).unwrap().ignored_keys
    }

    #[test]
    fn a_misspelt_provider_is_reported_with_what_was_meant() {
        for (section, key, name, hint) in [
            ("provider.openai", "base_url", "`provider`", "`providers`?"),
            (
                "providers.openai-compatible.x",
                "endpoint",
                "`providers.openai-compatible`",
                "`providers.openai_compatible`?",
            ),
            (
                "providers.lmstudio",
                "base_url",
                "`providers.lmstudio`",
                "[providers.openai_compatible.lmstudio]",
            ),
            (
                "providers.openai",
                "endpoint",
                "`providers.openai.endpoint`",
                "`base_url`?",
            ),
        ] {
            let found = warnings(&format!("[{section}]\n{key} = \"http://127.0.0.1:1/v1\"\n"));
            assert_eq!(found.len(), 1, "{found:?}");
            assert!(found[0].contains("c.toml: "), "{found:?}");
            assert!(found[0].contains(name), "{found:?}");
            assert!(found[0].ends_with(hint), "{found:?}");
        }
        let found = warnings(
            "[providers.openai_compatible.x]\nendpoint = \"http://127.0.0.1:1\"\nmodel = \"m\"\n",
        );
        assert!(found[0].ends_with("`default_model`?"), "{found:?}");
    }

    #[test]
    fn unknown_settings_of_any_section_are_reported_but_not_without_end() {
        let found = warnings("[logging]\nlevle = \"debug\"\n");
        assert!(found[0].contains("`logging.levle`"), "{found:?}");

        let many: String = (0..15).map(|i| format!("\"k\\u001b{i}\" = 1\n")).collect();
        let found = warnings(&many);
        assert_eq!(found.len(), 11, "{found:?}");
        assert!(found[10].starts_with("5 more"), "{found:?}");
        assert!(!found.concat().contains('\u{1b}'));
    }

    /// The warning names the file to correct.
    #[test]
    fn the_file_that_sets_the_key_is_named() {
        let dir = tempfile::tempdir().unwrap();
        let [first, second] = ["first.toml", "second.toml"].map(|name| dir.path().join(name));
        std::fs::write(&first, "[logging]\nlevle = \"a\"\n").unwrap();
        std::fs::write(&second, "[logging]\nlevel = \"warn\"\n").unwrap();
        let config = Config::from_layers(&[first, second]).unwrap();
        assert_eq!(config.logging.level, "warn");
        assert_eq!(config.ignored_keys.len(), 1);
        assert!(config.ignored_keys[0].contains("first.toml"));
    }

    /// Written without `..`: a new field does not compile until it is here,
    /// and then fails until it is in the lists.
    #[test]
    fn the_lists_hold_every_key_of_the_provider_sections() {
        let images = ImageSettings {
            vision: Some(true),
            image_tokens: Some(1),
        };
        let provider = ProviderConfig {
            enabled: true,
            api_key: Some("k".into()),
            base_url: Some("u".into()),
            default_model: Some("m".into()),
            images,
        };
        let instance = OpenAICompatibleConfig {
            enabled: true,
            endpoint: "u".into(),
            default_model: Some("m".into()),
            api_key: Some("k".into()),
            api_key_env: Some("K".into()),
            context_window: Some(1),
            discover: true,
            local: Some(true),
            images,
            timeouts: OpenAICompatibleTimeouts::default(),
        };
        let keys = |table: toml::Table| table.keys().cloned().collect::<Vec<_>>();
        for key in keys(toml::Table::try_from(provider).unwrap()) {
            assert!(PROVIDER_KEYS.contains(&key.as_str()), "{key}");
        }
        for key in keys(toml::Table::try_from(instance).unwrap()) {
            assert!(INSTANCE_KEYS.contains(&key.as_str()), "{key}");
        }
    }

    /// What `crustly init` writes, and every section the example documents.
    #[test]
    fn documented_settings_are_known() {
        let written = toml::to_string(&Config::default()).unwrap();
        assert_eq!(warnings(&written), Vec::<String>::new());

        let example = include_str!("../../config.toml.example");
        let mut sections: Vec<String> = Vec::new();
        for line in example.lines() {
            let line = line.strip_prefix("# ").unwrap_or(line).trim_end();
            let header = line.split(" #").next().unwrap_or(line).trim_end();
            if header.starts_with('[') && header.ends_with(']') {
                sections.push(line.to_string());
            } else if let Some(section) = sections.last_mut() {
                let with = format!("{section}\n{line}");
                // Prose between the settings is no TOML.
                if with.parse::<toml::Table>().is_ok() {
                    *section = with;
                }
            }
        }
        assert!(sections.len() > 25, "{}", sections.len());
        for section in sections {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("c.toml");
            std::fs::write(&path, &section).unwrap();
            // A section alone may lack a required key.
            if let Ok(config) = Config::from_layers(&[path]) {
                let unknown = config.ignored_keys.iter();
                let unknown: Vec<_> = unknown.filter(|w| w.contains("not a setting")).collect();
                assert!(unknown.is_empty(), "{section}\n{unknown:?}");
            }
        }
    }
}
