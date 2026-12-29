//! A provider the real binary cannot use says why, on every system
//! (issue #154). `config_file_test.rs` covers the user's own directory.

use std::path::Path;
use std::process::Command;

/// Run crustly with no provider in the environment.
fn crustly(dir: &Path, args: &[&str]) -> (bool, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_crustly"));
    for (name, _) in std::env::vars_os() {
        let text = name.to_string_lossy().to_uppercase();
        let of_a_provider = ["_API_KEY", "_BASE_URL", "OLLAMA_", "AZURE_", "CRUSTLY_"];
        if of_a_provider.iter().any(|part| text.contains(part)) {
            command.env_remove(name);
        }
    }
    let output = command
        .args(args)
        .current_dir(dir)
        .env("CRUSTLY_DB_PATH", dir.join("t.db"))
        .output()
        .unwrap();
    let text = [output.stdout, output.stderr].concat();
    let text = String::from_utf8_lossy(&text).into_owned();
    (output.status.success(), text)
}

#[test]
fn a_provider_under_an_unknown_section_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let text = "[providers.lmstudio]\nbase_url = \"http://127.0.0.1:9/v1\"\n";
    for file in ["given.toml", "crustly.toml"] {
        std::fs::write(dir.path().join(file), text).unwrap();
    }
    for args in [&["config"][..], &["--config", "given.toml", "config"]] {
        let (ok, output) = crustly(dir.path(), args);
        assert!(ok, "{output}");
        assert!(output.contains("`providers.lmstudio`"), "{output}");
        let meant = "[providers.openai_compatible.lmstudio]";
        assert!(output.contains(meant), "{output}");
    }
}

#[test]
fn a_named_endpoint_is_read_without_a_warning() {
    let dir = tempfile::tempdir().unwrap();
    let text = "[providers.openai_compatible.local]\nendpoint = \"http://127.0.0.1:9/v1\"\n\
                default_model = \"my-model\"\n";
    std::fs::write(dir.path().join("given.toml"), text).unwrap();
    let (ok, output) = crustly(dir.path(), &["--config", "given.toml", "config"]);
    assert!(ok && output.contains("local: my-model"), "{output}");
    assert!(!output.contains("not a setting"), "{output}");
}
