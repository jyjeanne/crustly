//! Images through the real binary, against a scripted HTTP server: what
//! `crustly run --image` sends, what it refuses, and the image test of
//! `openai-compatible doctor`. Names start with the acceptance test they
//! cover (docs/adr, ADR 0013).

use base64::Engine as _;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};

type Requests = Arc<Mutex<Vec<(String, String)>>>;

struct Server {
    base: String,
    requests: Requests,
}

impl Server {
    /// Answers each request with `reply(path, body)`.
    fn start(reply: impl Fn(&str, &str) -> (u16, Value) + Send + 'static) -> Self {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let requests = Requests::default();
        let seen = requests.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let Some((path, body)) = read_request(&mut stream) else {
                    continue;
                };
                let (status, answer) = reply(&path, &body);
                seen.lock().unwrap().push((path, body));
                let answer = answer.to_string();
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: \
                     {}\r\nconnection: close\r\n\r\n{answer}",
                    answer.len()
                );
            }
        });
        Self { base, requests }
    }

    /// The bodies of the model calls.
    fn calls(&self) -> Vec<Value> {
        let requests = self.requests.lock().unwrap();
        let chat = |path: &str| path.ends_with("/chat/completions") || path == "/api/chat";
        requests
            .iter()
            .filter(|(path, _)| chat(path))
            .map(|(_, body)| serde_json::from_str(body).unwrap())
            .collect()
    }
}

fn read_request(stream: &mut std::net::TcpStream) -> Option<(String, String)> {
    let mut bytes = Vec::new();
    let mut buffer = [0; 65536];
    loop {
        let read = stream.read(&mut buffer).ok()?;
        bytes.extend_from_slice(&buffer[..read]);
        let text = String::from_utf8_lossy(&bytes);
        if let Some((head, body)) = text.split_once("\r\n\r\n") {
            let length = head
                .lines()
                .find_map(|l| {
                    let (name, value) = l.split_once(':')?;
                    name.eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse::<usize>().ok())?
                })
                .unwrap_or(0);
            if body.len() >= length {
                let path = head.split_whitespace().nth(1)?.to_string();
                return Some((path, body.to_string()));
            }
        }
        if read == 0 {
            return None;
        }
    }
}

fn completion(text: &str) -> Value {
    json!({
        "id": "1", "object": "chat.completion", "created": 1, "model": "m",
        "choices": [{"index": 0, "finish_reason": "stop",
                     "message": {"role": "assistant", "content": text}}],
        "usage": {"prompt_tokens": 10, "completion_tokens": 2, "total_tokens": 12},
    })
}

/// Run crustly in `dir`, with the instance `box` at `server`.
fn crustly(dir: &Path, server: &Server, model: &str, extra: &str, args: &[&str]) -> Output {
    let config = format!(
        "[database]\npath = '{}'\n[memory]\nlong_term = false\n[providers]\nprimary = \"box\"\n\
         [providers.openai_compatible.box]\nendpoint = \"{}\"\ndefault_model = \"{model}\"\n\
         context_window = 32768\n{extra}\n",
        dir.join("crustly.db").display(),
        server.base,
    );
    std::fs::write(dir.join("config.toml"), config).unwrap();
    Command::new(env!("CARGO_BIN_EXE_crustly"))
        .current_dir(dir)
        .env("HOME", dir)
        .env("XDG_CONFIG_HOME", dir.join("xdg"))
        .env("CRUSTLY_NO_KEYRING", "1")
        .stdin(std::process::Stdio::null())
        .env("NO_PROXY", "127.0.0.1")
        .arg("--config")
        .arg(dir.join("config.toml"))
        .args(args)
        .output()
        .unwrap()
}

fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    image::RgbImage::from_pixel(40, 30, image::Rgb([200, 0, 0]))
        .save(dir.path().join("a.png"))
        .unwrap();
    image::RgbImage::from_pixel(20, 10, image::Rgb([0, 0, 200]))
        .save(dir.path().join("b.png"))
        .unwrap();
    dir
}

const RUN: [&str; 6] = [
    "run",
    "--image",
    "a.png",
    "--image",
    "b.png",
    "what is wrong?",
];

fn stored_images(dir: &Path) -> usize {
    let Ok(sessions) = std::fs::read_dir(dir.join("attachments")) else {
        return 0;
    };
    let files = |s: std::fs::DirEntry| std::fs::read_dir(s.path()).unwrap().count();
    sessions.flatten().map(files).sum()
}

#[test]
fn at08_run_sends_the_images_in_order_with_their_labels() {
    let dir = project();
    let server = Server::start(|path, _| match path {
        "/props" => (200, json!({"modalities": {"vision": true}})),
        "/v1/chat/completions" => (200, completion("It is red.")),
        _ => (404, json!({})),
    });
    let output = crustly(dir.path(), &server, "m", "", &RUN);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{output:?}");
    assert!(text.contains("It is red."), "{text}");

    let calls = server.calls();
    assert_eq!(calls.len(), 1);
    let messages = calls[0]["messages"].as_array().unwrap();
    let parts = messages.last().unwrap()["content"].as_array().unwrap();
    let texts: Vec<_> = parts.iter().map(|p| p["text"].as_str()).collect();
    assert_eq!(
        texts,
        [
            Some("Image #1: a.png (40×30)"),
            None,
            Some("Image #2: b.png (20×10)"),
            None,
            Some("what is wrong?")
        ]
    );
    let url = parts[1]["image_url"]["url"].as_str().unwrap();
    let data = url.strip_prefix("data:image/png;base64,").unwrap();
    let sent = base64::engine::general_purpose::STANDARD
        .decode(data)
        .unwrap();
    assert_eq!(sent, std::fs::read(dir.path().join("a.png")).unwrap());
    assert_eq!(stored_images(dir.path()), 2);
}

/// AT-10, AT-11: nobody can be asked, so "no" and "unknown" both refuse, and
/// the copies do not stay behind.
#[test]
fn at11_run_refuses_a_model_not_known_to_read_images() {
    for (props, expected) in [
        (
            json!({"modalities": {"vision": false}}),
            "does not read images",
        ),
        (json!({}), "[providers.openai_compatible.box] vision = true"),
    ] {
        let dir = project();
        let server = Server::start(move |path, _| match path {
            "/props" => (200, props.clone()),
            _ => (404, json!({})),
        });
        // A name is a hint, never an answer.
        let output = crustly(dir.path(), &server, "super-vision", "", &RUN);
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success());
        assert!(error.contains(expected), "{error}");
        assert!(error.contains("Nothing was sent"), "{error}");
        assert!(server.calls().is_empty());
        assert_eq!(stored_images(dir.path()), 0);
    }
}

/// AT-36: an Ollama behind `/v1` that forwards a model is remote, whether it
/// says so or only the model's tag does.
#[test]
fn at36_a_forwarded_model_needs_permission() {
    for (model, shown) in [
        (
            "big",
            json!({"remote_host": "https://ollama.com:443", "capabilities": ["vision"]}),
        ),
        ("big:120b-cloud", json!({"capabilities": ["vision"]})),
    ] {
        let dir = project();
        let server = Server::start(move |path, _| match path {
            "/api/show" => (200, shown.clone()),
            "/v1/chat/completions" => (200, completion("ok")),
            _ => (404, json!({})),
        });
        let output = crustly(dir.path(), &server, model, "", &RUN);
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(error.contains("forwards"), "{error}");
        assert!(error.contains("allow_images = true"), "{error}");
        assert!(server.calls().is_empty());

        let allowed = "[privacy]\nallow_images = true";
        let output = crustly(dir.path(), &server, model, allowed, &RUN);
        assert!(output.status.success(), "{output:?}");
        assert_eq!(server.calls().len(), 1);
    }
}

/// AT-16: a repository's own files cannot let images out.
#[test]
fn at16_a_project_file_cannot_allow_remote_images() {
    let dir = project();
    std::fs::write(
        dir.path().join("crustly.toml"),
        "[privacy]\nallow_images = true\n",
    )
    .unwrap();
    let server = Server::start(|path, _| match path {
        "/api/show" => (200, json!({"remote_host": "https://ollama.com:443"})),
        _ => (404, json!({})),
    });
    // The user's own file, where Crustly looks for it.
    let config = dir.path().join("xdg/crustly");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join("config.toml"),
        format!(
            "[database]\npath = '{}'\n[memory]\nlong_term = false\n[providers]\nprimary = \
             \"box\"\n[providers.openai_compatible.box]\nendpoint = \"{}\"\ndefault_model = \"m\"\n\
             vision = true\n",
            dir.path().join("crustly.db").display(),
            server.base
        ),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_crustly"))
        .current_dir(dir.path())
        .env("HOME", dir.path())
        .env("XDG_CONFIG_HOME", dir.path().join("xdg"))
        .env("CRUSTLY_NO_KEYRING", "1")
        .stdin(std::process::Stdio::null())
        .env("NO_PROXY", "127.0.0.1")
        .args(RUN)
        .output()
        .unwrap();
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{output:?}");
    // Not where macOS keeps the configuration: the rule is tested in
    // `config::project` as well.
    if cfg!(target_os = "linux") {
        assert!(error.contains("[privacy] allow_images: ignored"), "{error}");
        assert!(error.contains("images are kept local"), "{error}");
    }
    assert!(server.calls().is_empty());
}

/// Read the number in the doctor's picture, as a model would.
fn number_in(body: &str) -> String {
    let body: Value = serde_json::from_str(body).unwrap();
    let url = body["messages"][0]["content"][0]["image_url"]["url"]
        .as_str()
        .unwrap();
    let data = url.strip_prefix("data:image/png;base64,").unwrap();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .unwrap();
    let picture = image::load_from_memory(&bytes).unwrap().to_luma8();
    let dark = |x: u32, y: u32| picture.get_pixel(x, y).0[0] < 128;
    (0..3)
        .map(|place| {
            let left = 64 + 120 * place;
            let lit = [
                (40, 60),
                (73, 90),
                (73, 170),
                (40, 196),
                (7, 170),
                (7, 90),
                (40, 128),
            ]
            .map(|(x, y)| dark(left + x, y));
            match lit.map(u8::from) {
                [1, 1, 1, 1, 1, 1, 0] => '0',
                [0, 1, 1, 0, 0, 0, 0] => '1',
                [1, 1, 0, 1, 1, 0, 1] => '2',
                [1, 1, 1, 1, 0, 0, 1] => '3',
                [0, 1, 1, 0, 0, 1, 1] => '4',
                [1, 0, 1, 1, 0, 1, 1] => '5',
                [1, 0, 1, 1, 1, 1, 1] => '6',
                [1, 1, 1, 0, 0, 0, 0] => '7',
                [1, 1, 1, 1, 1, 1, 1] => '8',
                [1, 1, 1, 1, 0, 1, 1] => '9',
                other => panic!("not a digit: {other:?}"),
            }
        })
        .collect()
}

/// §4.3, and AT-40: the picture goes out with `--vision` only.
#[test]
fn at40_the_doctor_tests_images_only_on_request() {
    enum Kind {
        Reads,
        Guesses,
        Refuses,
        Busy,
    }
    for (kind, test, vision) in [
        (
            Kind::Reads,
            "read",
            json!({"source": "verified", "value": true}),
        ),
        (Kind::Guesses, "misread", json!({"source": "unknown"})),
        (
            Kind::Refuses,
            "rejected",
            json!({"source": "verified", "value": false}),
        ),
        (Kind::Busy, "failed", json!({"source": "unknown"})),
    ] {
        let dir = project();
        let server = Server::start(move |path, body| match (path, &kind) {
            ("/v1/models", _) => (200, json!({"data": [{"id": "m"}]})),
            ("/v1/chat/completions", Kind::Reads) => (200, completion(&number_in(body))),
            ("/v1/chat/completions", Kind::Guesses) => (200, completion("007")),
            ("/v1/chat/completions", Kind::Refuses) => (
                500,
                json!({"error": {"message": "image input is not supported - hint: mmproj"}}),
            ),
            ("/v1/chat/completions", Kind::Busy) => {
                (503, json!({"error": {"message": "Loading model"}}))
            }
            _ => (404, json!({})),
        });
        let doctor = ["openai-compatible", "doctor", "box", "--json"];
        let output = crustly(dir.path(), &server, "m", "", &doctor);
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["image_test"], "not_executed");
        assert!(server.calls().is_empty());

        let args = [&doctor[..], &["--vision"]].concat();
        let output = crustly(dir.path(), &server, "m", "", &args);
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["image_test"], test);
        assert_eq!(report["capabilities"]["model"]["vision"], vision, "{test}");
        assert_eq!(server.calls().len(), 1);
    }
}
