//! What stops `crustly run`, through the real binary and a scripted model
//! server: the limits a long task without supervision used to meet.

use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::Command;
use std::sync::{Arc, Mutex};

/// What a run did: the model calls it made, and its JSON output.
struct Run {
    calls: Vec<Value>,
    output: Value,
    stderr: String,
}

/// The JSON body of a request; `None` for one without a body.
fn read_body(stream: &mut TcpStream) -> Option<Value> {
    let mut bytes = Vec::new();
    let mut buffer = [0; 65536];
    loop {
        let read = stream.read(&mut buffer).ok()?;
        bytes.extend_from_slice(&buffer[..read]);
        if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&bytes[..end]).to_ascii_lowercase();
            let length: usize = head
                .lines()
                .find_map(|l| l.strip_prefix("content-length:"))
                .and_then(|l| l.trim().parse().ok())
                .unwrap_or(0);
            if bytes.len() >= end + 4 + length {
                return serde_json::from_slice(&bytes[end + 4..]).ok();
            }
        }
        if read == 0 {
            return None;
        }
    }
}

/// Run `crustly run` with `agent` as `[agent]` settings. The model asks for
/// `tool(n)` in its nth reply, without a word, and answers once it has made
/// `rounds` calls or is offered no tool.
fn run(agent: &str, rounds: usize, tool: fn(usize) -> (&'static str, Value)) -> Run {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let calls: Arc<Mutex<Vec<Value>>> = Arc::default();
    let seen = calls.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let Some(body) = read_body(&mut stream) else {
                let _ = write!(
                    stream,
                    "HTTP/1.1 404 X\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
                );
                continue;
            };
            let mut calls = seen.lock().unwrap();
            calls.push(body);
            let n = calls.len();
            let offered = calls[n - 1]["tools"]
                .as_array()
                .is_some_and(|t| !t.is_empty());
            let (message, reason) = if offered && n <= rounds {
                let (name, arguments) = tool(n);
                let function = json!({"name": name, "arguments": arguments.to_string()});
                let call = json!({"id": format!("c{n}"), "type": "function", "function": function});
                let message = json!({"role": "assistant", "content": "", "tool_calls": [call]});
                (message, "tool_calls")
            } else {
                (json!({"role": "assistant", "content": "All done."}), "stop")
            };
            let answer = json!({
                "id": "1", "object": "chat.completion", "created": 1, "model": "m",
                "choices": [{"index": 0, "finish_reason": reason, "message": message}],
                "usage": {"prompt_tokens": 10, "completion_tokens": 2, "total_tokens": 12},
            })
            .to_string();
            let _ = write!(
                stream,
                "HTTP/1.1 200 X\r\ncontent-type: application/json\r\ncontent-length: \
                 {}\r\nconnection: close\r\n\r\n{answer}",
                answer.len()
            );
        }
    });

    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(
        &config,
        format!(
            "[database]\npath = '{}'\n[memory]\nlong_term = false\n[verification]\n\
             enabled = false\n[providers]\nprimary = \"box\"\n\
             [providers.openai_compatible.box]\nendpoint = \"{endpoint}\"\n\
             default_model = \"m\"\ncontext_window = 65536\n[agent]\n{agent}\n",
            dir.path().join("crustly.db").display(),
        ),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_crustly"))
        .current_dir(dir.path())
        .env("HOME", dir.path())
        .env("XDG_CONFIG_HOME", dir.path().join("xdg"))
        .env("CRUSTLY_NO_KEYRING", "1")
        .env("NO_PROXY", "127.0.0.1")
        .stdin(std::process::Stdio::null())
        .arg("--config")
        .arg(&config)
        .args(["run", "--auto-approve", "--format", "json", "do the task"])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(output.status.success(), "{stderr}");
    let calls = calls.lock().unwrap().clone();
    Run {
        calls,
        output: serde_json::from_slice(&output.stdout).unwrap(),
        stderr,
    }
}

fn look_for(n: usize) -> (&'static str, Value) {
    ("glob", json!({"pattern": format!("{n}.rs")}))
}

#[cfg(unix)]
fn same_command(_: usize) -> (&'static str, Value) {
    ("bash", json!({"command": "echo 2 failed"}))
}

/// Regression: a model that calls tools without comment was stopped after 6
/// rounds, whatever `max_tool_rounds` said.
#[test]
fn a_silent_model_works_until_it_is_done() {
    let run = run("max_tool_rounds = 50", 12, look_for);
    assert_eq!(run.calls.len(), 13, "{}", run.stderr);
    assert_eq!(run.output["content"], "All done.");
    assert_eq!(run.output["stopped"], Value::Null);
    assert!(!run.stderr.contains("was stopped"), "{}", run.stderr);
}

#[test]
fn a_limit_on_silent_rounds_applies_when_it_is_set_and_is_reported() {
    let run = run("max_silent_rounds = 4", 12, look_for);
    assert_eq!(run.calls.len(), 5, "4 rounds, then the last answer");
    let stopped = run.output["stopped"].as_str().unwrap();
    assert!(stopped.contains("4 tool calls"), "{stopped}");
    assert!(run.stderr.contains("was stopped"), "{}", run.stderr);
}

/// Regression: running the same command twice in a row ended the run.
#[cfg(unix)]
#[test]
fn the_same_command_may_run_twice_and_is_a_loop_the_third_time() {
    let twice = run("", 2, same_command);
    assert_eq!(twice.output["stopped"], Value::Null, "{}", twice.stderr);

    let stuck = run("", 12, same_command);
    assert_eq!(
        stuck.calls.len(),
        4,
        "2 runs, the refused third, the answer"
    );
    let stopped = stuck.output["stopped"].as_str().unwrap();
    assert!(stopped.contains("3 times in a row"), "{stopped}");
}

/// Regression: every reply was cut at 4,096 tokens.
#[test]
fn the_length_of_a_reply_can_be_set_for_a_model() {
    let limit = |run: &Run| run.calls[0]["max_tokens"].as_u64().unwrap();
    assert_eq!(limit(&run("", 0, look_for)), 4096);

    let raised = "max_reply_tokens = 8192\n[agent.model_reply_tokens]\n\"m\" = 16384";
    assert_eq!(limit(&run(raised, 0, look_for)), 16_384);

    let all = limit(&run("max_reply_tokens = 0", 0, look_for));
    assert!((16_384..65_536).contains(&all), "what is left: {all}");
}

/// `[tools] shell = "powershell"`, the default on Windows: one shell is
/// offered, on both tool profiles, and the prompt names no other.
#[test]
fn powershell_is_the_only_shell_offered_when_it_is_chosen() {
    for profile in ["core", "full"] {
        let settings = format!("[tools]\nshell = \"powershell\"\nprofile = \"{profile}\"");
        let run = run(&settings, 0, look_for);
        let request = &run.calls[0];
        let tools = request["tools"].as_array().unwrap();
        let offered: Vec<&str> = tools
            .iter()
            .filter_map(|t| t["function"]["name"].as_str())
            .collect();
        assert!(offered.contains(&"powershell"), "{profile}: {offered:?}");
        assert!(!offered.contains(&"bash"), "{profile}: {offered:?}");
        let system = request["messages"][0].to_string();
        assert!(system.contains("powershell") && !system.contains("bash"));
    }
}
