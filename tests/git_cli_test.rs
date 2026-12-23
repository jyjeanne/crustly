//! `crustly git`, as a user runs it (docs/git-checkpoints.md §11).
#![cfg(unix)]

use crustly::config::GitConfig;
use crustly::git::{GitService, PlanStep};
use crustly::llm::agent::edit_set::recorder::Writes;
use crustly::services::{ServiceContext, SessionService};
use std::path::Path;
use std::process::{Command, Output};
use std::sync::Arc;

struct Bench {
    home: tempfile::TempDir,
    project: tempfile::TempDir,
}

impl Bench {
    fn command(&self, program: &str, args: &[&str]) -> Output {
        Command::new(program)
            .args(args)
            .current_dir(self.project.path())
            .env("HOME", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("XDG_CACHE_HOME", self.home.path())
            .output()
            .unwrap()
    }

    fn git(&self, args: &[&str]) -> String {
        let output = self.command("git", args);
        assert!(output.status.success(), "{args:?}: {output:?}");
        String::from_utf8_lossy(&output.stdout)
            .trim_end()
            .to_string()
    }

    /// Exit code, stdout and stderr of `crustly git ...`.
    fn crustly(&self, args: &[&str]) -> (i32, String, String) {
        let args = [&["git"], args].concat();
        let output = self.command(env!("CARGO_BIN_EXE_crustly"), &args);
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        (
            output.status.code().unwrap(),
            text(&output.stdout),
            text(&output.stderr),
        )
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.project.path().join(name)).unwrap_or_default()
    }
}

async fn bench() -> (Bench, ServiceContext) {
    let bench = Bench {
        home: tempfile::tempdir().unwrap(),
        project: tempfile::tempdir().unwrap(),
    };
    let database = bench.home.path().join("crustly.db");
    let config = bench.home.path().join("crustly");
    std::fs::create_dir_all(&config).unwrap();
    let text = format!("[database]\npath = \"{}\"\n", database.display());
    std::fs::write(config.join("config.toml"), text).unwrap();
    bench.git(&["init", "-q", "-b", "main"]);
    bench.git(&["config", "user.name", "T"]);
    bench.git(&["config", "user.email", "t@example.com"]);
    std::fs::write(bench.project.path().join("a"), "1\n").unwrap();
    bench.git(&["add", "-A"]);
    bench.git(&["commit", "-qm", "first"]);
    let db = crustly::db::Database::connect(&database).await.unwrap();
    db.run_migrations().await.unwrap();
    (bench, ServiceContext::new(db.pool().clone()))
}

/// One task that writes `text` to `a`.
async fn task(project: &Path, context: &ServiceContext, text: &str) {
    let sessions = SessionService::new(context.clone());
    let session = sessions.create_session(None).await.unwrap().id;
    let root = std::fs::canonicalize(project).unwrap();
    let git = GitService::new(context.pool(), GitConfig::default(), root.clone());
    let recorder = Arc::new(git).recorder(session, PlanStep::default(), "write a");
    let writes = Writes::Files(vec![root.join("a")]);
    let recording = recorder.begin(writes, None).await.unwrap().unwrap();
    std::fs::write(root.join("a"), text).unwrap();
    recording.finish().await;
    recorder.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn exit_codes_and_effects() {
    let (bench, context) = bench().await;
    assert_eq!(bench.crustly(&["undo", "--yes"]).0, 3);
    assert_eq!(bench.crustly(&["commit", "--yes", "-m", "x"]).0, 3);
    assert_eq!(bench.crustly(&["checkpoints"]).0, 3);

    task(bench.project.path(), &context, "2\n").await;
    let (code, status, _) = bench.crustly(&["status", "--json"]);
    let status: serde_json::Value = serde_json::from_str(&status).unwrap();
    assert_eq!(code, 0);
    assert_eq!(status["crustly"][0]["path"], "a");
    assert!(bench.crustly(&["diff"]).1.contains("+2"));
    let (_, checkpoints, _) = bench.crustly(&["checkpoints", "--json"]);
    let checkpoints: serde_json::Value = serde_json::from_str(&checkpoints).unwrap();
    assert_eq!(checkpoints[0]["label"], "write a");
    let id = checkpoints[0]["id"].as_str().unwrap()[..8].to_string();

    // Without --yes nothing happens.
    assert_eq!(bench.crustly(&["undo"]).0, 2);
    assert_eq!(bench.read("a"), "2\n");
    std::fs::write(bench.project.path().join("a"), "user\n").unwrap();
    assert_eq!(bench.crustly(&["undo", "--yes"]).0, 2);
    assert_eq!(bench.read("a"), "user\n");
    std::fs::write(bench.project.path().join("a"), "2\n").unwrap();
    let (code, said, _) = bench.crustly(&["undo", &id, "--yes"]);
    assert!(
        code == 0 && said.contains("Restored 1 file(s): a"),
        "{said}"
    );
    assert_eq!(bench.read("a"), "1\n");

    task(bench.project.path(), &context, "3\n").await;
    let head = bench.git(&["rev-parse", "HEAD"]);
    let preview = ["commit", "--preview", "--json", "-m", "feat: three"];
    let (code, plan, _) = bench.crustly(&preview);
    let plan: serde_json::Value = serde_json::from_str(&plan).unwrap();
    assert_eq!(code, 0);
    assert_eq!(plan["message"], "feat: three\n");
    assert_eq!(plan["plan"]["files"][0]["path"], "a");
    assert_eq!(bench.crustly(&["commit", "-m", "feat: three"]).0, 2);
    assert_eq!(bench.git(&["rev-parse", "HEAD"]), head);
    let (code, _, error) = bench.crustly(&["commit", "--yes", "-m", "feat: three"]);
    assert_eq!(code, 0, "{error}");
    assert_eq!(bench.git(&["log", "-1", "--format=%s"]), "feat: three");
    assert_eq!(bench.git(&["status", "--porcelain"]), "");
}
