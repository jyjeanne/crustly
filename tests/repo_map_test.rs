//! The repo map end to end (docs/project-intelligence.md §8 and §15).
#![cfg(feature = "repo-map")]

use crustly::llm::agent::context::token_count;
use crustly::project::inventory::InventoryOptions;
use crustly::project::map::{MapRequest, MapService};
use crustly::project::StopSignal;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

fn repository() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(".git")).unwrap();
    write(
        dir.path(),
        "src/core.rs",
        "pub struct Engine;\nimpl Engine {\n    pub fn ignite(&self) -> u32 { 1 }\n}\n",
    );
    for i in 0..30 {
        write(
            dir.path(),
            &format!("src/user{i}.rs"),
            &format!(
                "use crate::core::Engine;\npub fn drive{i}(engine: &Engine) -> u32 {{ engine.ignite() }}\n"
            ),
        );
    }
    dir
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn stop() -> StopSignal {
    StopSignal::within(Duration::from_secs(60))
}

fn service(root: &Path) -> MapService {
    let root = std::fs::canonicalize(root).unwrap();
    MapService::new(root, InventoryOptions::default())
}

fn budget(budget: u32) -> MapRequest {
    MapRequest {
        budget,
        ..Default::default()
    }
}

#[tokio::test]
async fn the_budget_holds_and_the_shared_type_comes_first() {
    let dir = repository();
    let service = service(dir.path());
    for tokens in [0, 1, 40, 128, 300, 1024, 4096] {
        let map = service.map(&budget(tokens), &stop()).await.unwrap();
        assert!(token_count(&map.text) <= tokens, "{tokens}: {}", map.text);
    }
    let map = service.map(&budget(300), &stop()).await.unwrap();
    assert!(map.text.contains("src/core.rs"), "{}", map.text);
}

#[tokio::test]
async fn a_same_length_edit_after_the_first_kilobytes_is_seen() {
    let dir = repository();
    let filler = "// filler line to push the code down\n".repeat(200);
    write(
        dir.path(),
        "src/late.rs",
        &format!("{filler}pub fn before() {{}}\n"),
    );
    let service = service(dir.path());
    let request = MapRequest {
        focus: vec!["src/late.rs".into()],
        ..budget(1024)
    };
    let map = service.map(&request, &stop()).await.unwrap();
    assert!(map.text.contains("fn before"), "{}", map.text);
    write(
        dir.path(),
        "src/late.rs",
        &format!("{filler}pub fn after_() {{}}\n"),
    );
    let map = service.map(&request, &stop()).await.unwrap();
    assert!(map.text.contains("fn after_") && !map.text.contains("fn before"));

    std::fs::remove_file(dir.path().join("src/late.rs")).unwrap();
    let map = service.map(&budget(4096), &stop()).await.unwrap();
    assert!(!map.text.contains("late.rs"));
}

#[tokio::test]
async fn a_damaged_index_is_rebuilt() {
    let dir = repository();
    let first = service(dir.path())
        .map(&budget(1024), &stop())
        .await
        .unwrap();
    let cache = dir.path().join(".crustly/cache");
    // The connection closes on its own thread, and removes these files then.
    let open = || {
        std::fs::read_dir(&cache)
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().contains(".db-"))
    };
    for _ in 0..200 {
        if !open() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert!(!open(), "the index is still open");
    let mut damaged = 0;
    for entry in std::fs::read_dir(&cache).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(".db") {
            std::fs::write(entry.path(), b"not a database, ".repeat(400)).unwrap();
            damaged += 1;
        }
    }
    assert_eq!(damaged, 1);
    let second = service(dir.path())
        .map(&budget(1024), &stop())
        .await
        .unwrap();
    assert_eq!(first.text, second.text);
}

#[test]
fn every_process_gives_the_same_map() {
    let dir = repository();
    let home = tempfile::tempdir().unwrap();
    let mut maps: Vec<Vec<u8>> = std::thread::scope(|scope| {
        let runs: Vec<_> = (0..20)
            .collect::<Vec<i32>>()
            .chunks(10)
            .map(|chunk| {
                let (dir, home, count) = (&dir, &home, chunk.len());
                scope.spawn(move || {
                    (0..count)
                        .map(|i| {
                            let mut command = Command::new(env!("CARGO_BIN_EXE_crustly"));
                            command.args(["project", "map", "--max-tokens", "700"]);
                            if i % 3 == 0 {
                                command.arg("--refresh");
                            }
                            let output = command
                                .current_dir(dir.path())
                                .env("HOME", home.path())
                                .env("USERPROFILE", home.path())
                                .env("APPDATA", home.path())
                                .env("XDG_CONFIG_HOME", home.path())
                                .env("CRUSTLY_NO_KEYRING", "1")
                                .output()
                                .unwrap();
                            assert!(output.status.success(), "{output:?}");
                            output.stdout
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        runs.into_iter().flat_map(|r| r.join().unwrap()).collect()
    });
    maps.dedup();
    assert_eq!(maps.len(), 1);
    assert!(!maps[0].is_empty());
}
