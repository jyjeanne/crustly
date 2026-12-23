//! `crustly verify` and `crustly run` as programs: what goes to stdout, and
//! the exit codes (docs/verification-engine.md §11.3, AT-4, AT-9, AT-46).
#![cfg(unix)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::process::{Command, Output};

struct Project {
    dir: tempfile::TempDir,
    home: tempfile::TempDir,
}

fn project(checks: &[(&str, bool, &str)], endpoint: &str) -> Project {
    let dir = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join(".crustly")).unwrap();
    let mut text = "version = 1\n".to_string();
    for (id, required, script) in checks {
        text.push_str(&format!(
            "[[check]]\nid = \"{id}\"\nkind = \"lint\"\nrequired = {required}\n\
             run = [\"sh\", \"-c\", \"{script}\"]\n"
        ));
    }
    std::fs::write(dir.path().join(".crustly/verification.toml"), text).unwrap();
    let config = format!(
        "[database]\npath = \"{}\"\n[providers]\nprimary = \"fake\"\n\
         [providers.openai_compatible.fake]\nendpoint = \"{endpoint}/v1\"\n\
         default_model = \"m\"\ncontext_window = 65536\ndiscover = false\n",
        home.path().join("c.db").display()
    );
    std::fs::write(home.path().join("config.toml"), config).unwrap();
    Project { dir, home }
}

impl Project {
    fn crustly(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_crustly"))
            .arg("--config")
            .arg(self.home.path().join("config.toml"))
            .args(args)
            .current_dir(self.dir.path())
            .env("HOME", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path())
            .env("NO_PROXY", "127.0.0.1")
            .output()
            .unwrap()
    }

    /// The JSON on stdout, all of it, and the exit code.
    fn json(&self, args: &[&str]) -> (serde_json::Value, i32) {
        let output = self.crustly(args);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let json = serde_json::from_str(&stdout)
            .unwrap_or_else(|e| panic!("{e}: stdout {stdout}\nstderr {stderr}"));
        (json, output.status.code().unwrap())
    }
}

#[test]
fn verify_exits_with_the_verdict() {
    for (check, code, verdict) in [
        (("c", true, "exit 0"), 0, "verified"),
        (("c", false, "exit 1"), 0, "partial"),
        (("c", true, "exit 1"), 20, "failed"),
        (("c", true, "no-such-program-x"), 20, "failed"),
    ] {
        let project = project(&[check], "http://127.0.0.1:9");
        let (json, exit) = project.json(&["verify", "--json", "--trust-verification"]);
        assert_eq!(json["verification"]["verdict"], verdict, "{json}");
        assert_eq!(exit, code, "{json}");
    }
    let project = project(&[("c", true, "touch ran")], "http://127.0.0.1:9");
    let (json, exit) = project.json(&["verify", "--json"]);
    assert_eq!(json["verification"]["verdict"], "inconclusive", "{json}");
    assert_eq!(exit, 21);
    assert!(!project.dir.path().join("ran").exists());
    // Trust needs a person at a terminal.
    let output = project.crustly(&["verify", "trust"]);
    assert_eq!(output.status.code(), Some(1));
    let (json, _) = project.json(&["verify", "status", "--json"]);
    assert_eq!(json["checks"][0]["trust"], "not trusted", "{json}");
    assert_eq!(project.crustly(&["verify", "nope"]).status.code(), Some(1));
}

/// A server whose model writes `new.txt` and then claims success. Its
/// address.
fn model() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut reader = BufReader::new(stream.unwrap());
            let mut length = 0;
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap_or(0) > 2 {
                let lower = line.to_ascii_lowercase();
                if let Some(value) = lower.strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap();
                }
                line.clear();
            }
            let mut body = vec![0; length];
            if reader.read_exact(&mut body).is_err() {
                continue;
            }
            let wrote = String::from_utf8_lossy(&body).contains("\"tool_call_id\"");
            let (message, finish) = if wrote {
                let answer = serde_json::json!({
                    "role": "assistant", "content": "All tests pass."
                });
                (answer, "stop")
            } else {
                let arguments = r#"{"path":"new.txt","content":"x\n"}"#;
                let call = serde_json::json!({
                    "role": "assistant", "content": null, "tool_calls": [{
                        "id": "c1", "type": "function",
                        "function": { "name": "write_file", "arguments": arguments }
                    }]
                });
                (call, "tool_calls")
            };
            let reply = serde_json::json!({
                "id": "1", "object": "chat.completion", "created": 1, "model": "m",
                "choices": [{ "index": 0, "message": message, "finish_reason": finish }],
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

#[test]
fn run_prints_only_json_and_exits_with_the_verdict() {
    let server = model();
    for (script, trust, code, verdict) in [
        ("exit 0", true, 0, "verified"),
        ("exit 1", true, 20, "failed"),
        ("exit 0", false, 21, "inconclusive"),
    ] {
        let project = project(&[("c", true, script)], &server);
        let mut args = vec!["run", "--auto-approve", "--format", "json", "Write new.txt"];
        args.extend(trust.then_some("--trust-verification"));
        let (json, exit) = project.json(&args);
        assert!(project.dir.path().join("new.txt").exists(), "{json}");
        assert_eq!(json["verification"]["verdict"], verdict, "{json}");
        assert_eq!(json["verification"]["changed"][0], "new.txt", "{json}");
        assert_eq!(exit, code, "{json}");
    }
}
