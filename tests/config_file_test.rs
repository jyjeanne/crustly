//! The user's configuration file, read from disk by the real binary with no
//! provider variable in the environment (issue #154).
//!
//! Not on Windows: the configuration directory comes from the system there,
//! and a test cannot move it.
#![cfg(not(windows))]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::TempDir;

struct Home {
    dir: TempDir,
}

impl Home {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        std::fs::create_dir_all(dir.path().join(".config/crustly")).unwrap();
        std::fs::create_dir_all(dir.path().join("work")).unwrap();
        Self { dir }
    }

    fn user_file(&self, name: &str) -> PathBuf {
        self.dir.path().join(".config/crustly").join(name)
    }

    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.user_file(name), text).unwrap();
    }

    /// Run crustly and return (success, stdout and stderr).
    fn crustly_in(&self, cwd: &Path, args: &[&str]) -> (bool, String) {
        let output = Command::new(env!("CARGO_BIN_EXE_crustly"))
            .args(args)
            .current_dir(cwd)
            // Nothing from the machine that runs the tests.
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("HOME", self.dir.path())
            .output()
            .unwrap();
        let text = [output.stdout, output.stderr].concat();
        (
            output.status.success(),
            String::from_utf8_lossy(&text).into_owned(),
        )
    }

    fn crustly(&self, args: &[&str]) -> (bool, String) {
        self.crustly_in(&self.dir.path().join("work"), args)
    }
}

/// An OpenAI-compatible server that answers every request with "PONG".
fn server() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/v1", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut reader = BufReader::new(stream.unwrap());
            let mut length = 0;
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap_or(0) > 2 {
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap();
                }
                line.clear();
            }
            let _ = reader.read_exact(&mut vec![0; length]);
            let reply = serde_json::json!({
                "id": "1", "object": "chat.completion", "created": 1, "model": "m",
                "choices": [{
                    "index": 0,
                    "message": { "role": "assistant", "content": "PONG" },
                    "finish_reason": "stop"
                }],
                "usage": { "prompt_tokens": 5, "completion_tokens": 2, "total_tokens": 7 }
            })
            .to_string();
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n",
                reply.len()
            );
            let _ = reader.get_mut().write_all((head + &reply).as_bytes());
        }
    });
    address
}

fn named(url: &str, model: &str) -> String {
    format!(
        "[providers.openai_compatible.local]\nendpoint = \"{url}\"\ndefault_model = \"{model}\"\n"
    )
}

#[test]
fn a_provider_in_the_user_file_answers_without_environment_variables() {
    let url = server();
    let legacy = format!(
        "[providers.openai]\nenabled = true\nbase_url = \"{url}\"\ndefault_model = \"m\"\n"
    );
    for file in ["config.toml", "crustly.toml"] {
        for text in [named(&url, "m"), legacy.clone()] {
            let home = Home::new();
            home.write(file, &text);
            let (ok, output) = home.crustly(&["run", "ping"]);
            assert!(ok && output.contains("PONG"), "{file}\n{text}\n{output}");
            // Newer versions of this dependency print an advert for a model
            // they do not know (see Cargo.toml).
            assert!(!output.contains("llm-prices"), "{output}");
        }
    }
}

#[test]
fn a_provider_added_to_the_file_init_writes_is_used() {
    let home = Home::new();
    let (ok, output) = home.crustly(&["init"]);
    assert!(ok, "{output}");
    // The path it prints is the one to edit.
    let path = output
        .lines()
        .find_map(|line| line.split_once("initialized at: "))
        .map(|(_, path)| PathBuf::from(path.trim()))
        .unwrap();
    let text = std::fs::read_to_string(&path).unwrap() + "\n" + &named(&server(), "m");
    std::fs::write(&path, text).unwrap();

    let (ok, output) = home.crustly(&["run", "ping"]);
    assert!(ok && output.contains("PONG"), "{output}");
}

#[test]
fn config_shows_the_files_read_and_a_named_endpoint() {
    let home = Home::new();
    let (_, output) = home.crustly(&["config"]);
    assert!(output.contains("none found"), "{output}");

    home.write("crustly.toml", &named("http://127.0.0.1:9/v1", "my-model"));
    let (ok, output) = home.crustly(&["config"]);
    assert!(ok, "{output}");
    let file = home.user_file("crustly.toml").display().to_string();
    assert!(output.contains(&file), "{output}");
    assert!(output.contains("local: my-model"), "{output}");
    assert!(output.contains("http://127.0.0.1:9/v1"), "{output}");
}

#[test]
fn config_toml_wins_and_the_unread_file_is_named() {
    let home = Home::new();
    home.write("config.toml", &named("http://127.0.0.1:9/v1", "first"));
    home.write("crustly.toml", &named("http://127.0.0.1:9/v1", "second"));
    let (ok, output) = home.crustly(&["config"]);
    assert!(ok, "{output}");
    assert!(output.contains("local: first"), "{output}");
    assert!(output.contains("crustly.toml is not read"), "{output}");
}

#[test]
fn init_does_not_hide_a_crustly_toml_in_use() {
    let home = Home::new();
    home.write("crustly.toml", &named("http://127.0.0.1:9/v1", "m"));
    let (ok, output) = home.crustly(&["init"]);
    assert!(!ok && output.contains("already exists"), "{output}");
    assert!(!home.user_file("config.toml").exists());
}

/// From that directory it is also `./crustly.toml`, a project's file, whose
/// server on another machine would be refused.
#[test]
fn the_user_file_stays_trusted_from_its_own_directory() {
    let home = Home::new();
    home.write("crustly.toml", &named("https://llm.example.com/v1", "m"));
    let (ok, output) = home.crustly_in(&home.dir.path().join(".config/crustly"), &["config"]);
    assert!(ok, "{output}");
    assert!(output.contains("https://llm.example.com/v1"), "{output}");
    assert!(!output.contains("ignored"), "{output}");
}

#[test]
fn without_a_provider_the_error_names_the_file_to_write() {
    let home = Home::new();
    let (ok, output) = home.crustly(&["run", "ping"]);
    assert!(!ok);
    assert!(output.contains("No provider configured"), "{output}");
    assert!(output.contains("config.toml"), "{output}");
}
