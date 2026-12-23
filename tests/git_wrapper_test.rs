//! `crustly` in the place of git, in processes the agent starts
//! (docs/git-checkpoints.md §8.1, AT-48, AT-49).
#![cfg(unix)]

use crustly::git::wrapper;
use std::collections::HashMap;
use std::path::Path;
use std::process::{Command, Output};
use std::time::{Duration, Instant};

fn run(program: &str, args: &[&str], dir: &Path, env: &HashMap<String, String>) -> Output {
    Command::new(program)
        .args(args)
        .current_dir(dir)
        .envs(env)
        .output()
        .unwrap()
}

fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a"), "1\n").unwrap();
    std::fs::write(dir.path().join("release.sh"), "git reset -q --hard\n").unwrap();
    let setup = "git init -q -b main && git config user.name T && git config user.email t@e.com \
                 && git add -A && git commit -qm first && echo user > a";
    let done = run("sh", &["-c", setup], dir.path(), &HashMap::new());
    assert!(done.status.success(), "{done:?}");
    dir
}

#[test]
fn scripts_cannot_destroy_work_in_the_users_repository() {
    let cache = tempfile::tempdir().unwrap();
    // The only test of this file, so nothing else reads it meanwhile.
    std::env::set_var("XDG_CACHE_HOME", cache.path());
    std::env::set_var("HOME", cache.path());
    let users = project();
    let program = Path::new(env!("CARGO_BIN_EXE_crustly"));
    let env = wrapper::environment(program, users.path()).unwrap();
    let text = |dir: &Path| std::fs::read_to_string(dir.join("a")).unwrap();

    let refused = run("sh", &["release.sh"], users.path(), &env);
    assert_eq!(refused.status.code(), Some(126), "{refused:?}");
    let said = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(said.contains("refused `git reset -q --hard`"), "{said}");
    assert_eq!(text(users.path()), "user\n");
    let python = "import subprocess,sys; sys.exit(subprocess.call(['git','clean','-fdx']))";
    if Command::new("python3").arg("--version").output().is_ok() {
        let refused = run("python3", &["-c", python], users.path(), &env);
        assert_eq!(refused.status.code(), Some(126));
    }

    // The rest is git as ever: output, input, exit code.
    let log = run("git", &["log", "--format=%s"], users.path(), &env);
    assert_eq!(log.stdout, b"first\n");
    let failed = run(
        "git",
        &["rev-parse", "--verify", "-q", "nope"],
        users.path(),
        &env,
    );
    assert_eq!(failed.status.code(), Some(1));
    let commit = run("git", &["commit", "-aqm", "second"], users.path(), &env);
    assert!(commit.status.success(), "{commit:?}");

    // Two builds, one started by the other, do not call each other for ever.
    let build = cache.path().join("crustly-dev");
    std::fs::copy(program, &build).unwrap();
    let inner = wrapper::environment(&build, users.path()).unwrap();
    let dir = |env: &HashMap<String, String>| env["PATH"].split(':').next().unwrap().to_string();
    let mut both = env.clone();
    both.insert(
        "PATH".to_string(),
        format!("{}:{}", dir(&inner), env["PATH"]),
    );
    // macOS has no `timeout` program.
    let mut version = Command::new("git")
        .arg("--version")
        .current_dir(users.path())
        .envs(&both)
        .spawn()
        .unwrap();
    let limit = Instant::now() + Duration::from_secs(20);
    let status = loop {
        if let Some(status) = version.try_wait().unwrap() {
            break status;
        }
        if Instant::now() > limit {
            version.kill().unwrap();
            version.wait().unwrap();
            panic!("the two builds call each other");
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    assert!(status.success(), "{status:?}");

    // Nor can one of the project's checks (AT-48).
    let checks =
        "version = 1\n[[check]]\nid = \"x\"\nkind = \"test\"\nrun = [\"sh\", \"release.sh\"]\n";
    std::fs::create_dir(users.path().join(".crustly")).unwrap();
    std::fs::write(users.path().join(".crustly/verification.toml"), checks).unwrap();
    std::fs::write(users.path().join("a"), "again\n").unwrap();
    let database = cache.path().join("crustly.db").display().to_string();
    let settings = HashMap::from([("CRUSTLY_DB_PATH".to_string(), database)]);
    let verify = ["verify", "--trust-verification"];
    let checked = run(&program.to_string_lossy(), &verify, users.path(), &settings);
    assert_eq!(checked.status.code(), Some(20), "{checked:?}");
    let said = String::from_utf8_lossy(&checked.stdout).into_owned();
    assert!(said.contains("refused `git reset -q --hard`"), "{said}");
    assert_eq!(text(users.path()), "again\n");

    // Another repository is none of our business.
    let other = project();
    let done = run("sh", &["release.sh"], other.path(), &env);
    assert!(done.status.success(), "{done:?}");
    assert_eq!(text(other.path()), "1\n");
}
