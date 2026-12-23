//! What is known about sending images to a model: whether it reads them, and
//! whether a local server passes them on to another one (ADR 0013).
//!
//! A model's name is never an answer, except for the documented families of
//! a vendor's own API.

use super::capability::{Cap, Fingerprint};
use super::openai_compatible::{models_url, root_url};
pub use crate::config::ImageSettings;
use reqwest::Url;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How long a server has to describe itself. Detection runs before a message
/// with images is sent, so the user is waiting.
const DETECT_TIMEOUT: Duration = Duration::from_secs(3);

impl ImageSettings {
    /// The user's answer when there is one, else `found`. Read first:
    /// [`Cap::merge`] keeps the first of two declarations.
    pub fn vision_or(&self, found: Cap) -> Cap {
        self.vision.map_or(Cap::Unknown, Cap::Declared).merge(found)
    }

    /// These settings, with `other` for what they leave out.
    #[must_use]
    pub fn or(self, other: Self) -> Self {
        Self {
            vision: self.vision.or(other.vision),
            image_tokens: self.image_tokens.or(other.image_tokens),
        }
    }
}

/// Whether a local server hands a model's requests to another one, as Ollama
/// does for its cloud models.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Relay {
    /// The model runs where the server is.
    No,
    /// Requests are forwarded.
    Yes,
    /// Not established: treated like `Yes`.
    #[default]
    Unknown,
}

/// What a server said about one model.
#[derive(Debug, Clone, Default)]
pub struct Detected {
    pub vision: Cap,
    pub relay: Relay,
    pub fingerprint: Option<Fingerprint>,
}

/// The last description of each model of a server. A failed attempt leaves
/// the earlier one in place.
#[derive(Debug, Clone, Default)]
pub struct DetectedModels(Arc<Mutex<HashMap<String, Detected>>>);

impl DetectedModels {
    pub fn get(&self, model: &str) -> Detected {
        let models = self.0.lock().unwrap_or_else(|e| e.into_inner());
        models.get(model).cloned().unwrap_or_default()
    }

    pub fn record(&self, model: &str, found: Option<Detected>) {
        if let Some(found) = found {
            let mut models = self.0.lock().unwrap_or_else(|e| e.into_inner());
            models.insert(model.to_string(), found);
        }
    }
}

/// Whether a model name carries Ollama's `cloud` tag: `glm-5:cloud`,
/// `gpt-oss:120b-cloud`.
pub fn has_cloud_tag(model: &str) -> bool {
    model
        .rsplit_once(':')
        .map(|(_, tag)| tag.to_ascii_lowercase())
        .is_some_and(|tag| tag == "cloud" || tag.ends_with("-cloud"))
}

/// Claude models documented to accept images: all since Claude 3.
pub fn anthropic_vision(model: &str) -> Cap {
    const FAMILIES: &[&str] = &[
        "claude-3",
        "claude-opus-",
        "claude-sonnet-",
        "claude-haiku-",
        "claude-fable-",
    ];
    documented(FAMILIES, &[], model)
}

/// Gemini and Gemma models documented to accept images.
pub fn gemini_vision(model: &str) -> Cap {
    if model.starts_with("gemma-3-1b") {
        return Cap::Declared(false);
    }
    const FAMILIES: &[&str] = &[
        "gemini-1.5-",
        "gemini-2.",
        "gemini-3",
        "gemma-3-4b",
        "gemma-3-12b",
        "gemma-3-27b",
        "gemma-4-",
    ];
    documented(FAMILIES, &["tts", "audio", "embedding", "live"], model)
}

/// OpenAI models documented to accept images, on OpenAI's own API.
pub fn openai_vision(model: &str) -> Cap {
    const FAMILIES: &[&str] = &[
        "gpt-4o",
        "gpt-4.1",
        "gpt-4-turbo-2024-04-09",
        "gpt-4.5",
        "gpt-5",
        "o1",
        "o3",
        "o4-mini",
    ];
    // `gpt-4-turbo-preview` and `gpt-4` read text only, and so do these.
    const EXCEPT: &[&str] = &[
        "audio",
        "realtime",
        "transcribe",
        "tts",
        "search",
        "o1-mini",
        "o1-preview",
        "o3-mini",
    ];
    if model == "gpt-4-turbo" {
        return Cap::Declared(true);
    }
    documented(FAMILIES, EXCEPT, model)
}

/// Qwen models documented to accept images, on Alibaba's own API.
pub fn qwen_vision(model: &str) -> Cap {
    const FAMILIES: &[&str] = &["qwen-vl-", "qwen2-vl-", "qwen2.5-vl-", "qwen3-vl-", "qvq-"];
    documented(FAMILIES, &[], model)
}

fn documented(families: &[&str], except: &[&str], model: &str) -> Cap {
    if families.iter().any(|f| model.starts_with(f)) && !except.iter().any(|e| model.contains(e)) {
        Cap::Declared(true)
    } else {
        Cap::Unknown
    }
}

/// `url` as shown to the user and compared: without credentials or query.
pub fn display_endpoint(url: &str) -> String {
    match Url::parse(url) {
        Ok(mut url) => {
            let _ = url.set_username("");
            let _ = url.set_password(None);
            url.set_query(None);
            url.set_fragment(None);
            url.to_string().trim_end_matches('/').to_string()
        }
        Err(_) => "invalid address".to_string(),
    }
}

/// A server's answer to a question about itself.
enum Answer {
    Json(Value),
    /// It answered, but not to this question.
    No,
    /// It could not be asked.
    Silent,
}

async fn ask(request: reqwest::RequestBuilder, api_key: Option<&str>) -> Answer {
    let request = match api_key {
        Some(key) => request.bearer_auth(key.trim()),
        None => request,
    };
    match request.timeout(DETECT_TIMEOUT).send().await {
        Ok(response) if response.status().is_success() => {
            response.json().await.map_or(Answer::No, Answer::Json)
        }
        Ok(_) => Answer::No,
        Err(_) => Answer::Silent,
    }
}

/// Ask an Ollama server about `model` (`/api/show`).
///
/// A direct request: ollama-rs does not expose `remote_host`, which names
/// the server a cloud model is forwarded to.
pub async fn detect_ollama(
    client: &reqwest::Client,
    server: &Url,
    model: &str,
) -> Option<Detected> {
    match show(client, server, model, None).await {
        Answer::Json(shown) => Some(from_show(&shown)),
        Answer::No | Answer::Silent => None,
    }
}

async fn show(
    client: &reqwest::Client,
    server: &Url,
    model: &str,
    api_key: Option<&str>,
) -> Answer {
    let request = client
        .post(root_url(server, "/api/show"))
        .json(&json!({ "model": model }));
    ask(request, api_key).await
}

fn from_show(shown: &Value) -> Detected {
    let forwarded = ["remote_host", "remote_model"].iter().any(|key| {
        shown
            .get(key)
            .is_some_and(|v| !v.is_null() && v.as_str() != Some(""))
    });
    Detected {
        // Older versions do not send the list: no evidence.
        vision: shown
            .get("capabilities")
            .and_then(Value::as_array)
            .map_or(Cap::Unknown, |list| {
                Cap::Detected(list.iter().any(|c| c.as_str() == Some("vision")))
            }),
        relay: if forwarded { Relay::Yes } else { Relay::No },
        fingerprint: None,
    }
}

/// Ask an OpenAI-compatible server about `model`: `/props` and `/v1/models`,
/// and `/api/show` on a local one, which may be Ollama.
pub async fn detect_compatible(
    client: &reqwest::Client,
    endpoint: &Url,
    api_key: Option<&str>,
    model: &str,
    local: bool,
) -> Option<Detected> {
    let shown = async {
        match local {
            true => show(client, endpoint, model, api_key).await,
            false => Answer::No,
        }
    };
    let (props, models, shown) = tokio::join!(
        ask(client.get(root_url(endpoint, "/props")), api_key),
        ask(client.get(models_url(endpoint)), api_key),
        shown
    );
    if matches!(
        (&props, &models, &shown),
        (Answer::Silent, Answer::Silent, Answer::Silent)
    ) {
        return None;
    }

    let mut found = match &shown {
        Answer::Json(shown) => from_show(shown),
        // It answers, and it is not Ollama, or does not know the model.
        Answer::No => Detected {
            relay: Relay::No,
            ..Detected::default()
        },
        Answer::Silent => Detected::default(),
    };
    let mut fingerprint = Fingerprint::default();
    if let Answer::Json(props) = &props {
        found.vision = found.vision.merge(vision_from_props(props));
        fingerprint = Fingerprint::from_props(props);
    }
    if let Answer::Json(models) = &models {
        found.vision = found.vision.merge(vision_from_models(models, model));
        fingerprint.model = only_model(models);
    }
    found.fingerprint = Some(fingerprint).filter(Fingerprint::is_known);
    Some(found)
}

/// `modalities.vision` in `/props`.
pub fn vision_from_props(props: &Value) -> Cap {
    props
        .pointer("/modalities/vision")
        .and_then(Value::as_bool)
        .map_or(Cap::Unknown, Cap::Detected)
}

/// `architecture.input_modalities` of `model` in `/v1/models`.
pub fn vision_from_models(models: &Value, model: &str) -> Cap {
    models
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|entry| entry.get("id").and_then(Value::as_str) == Some(model))
        .and_then(|entry| entry.pointer("/architecture/input_modalities"))
        .and_then(Value::as_array)
        .map_or(Cap::Unknown, |kinds| {
            Cap::Detected(kinds.iter().any(|k| k.as_str() == Some("image")))
        })
}

/// The model a server has loaded, when it lists just one: some answer with
/// it whatever name is asked for.
fn only_model(models: &Value) -> Option<String> {
    match models.get("data")?.as_array()?.as_slice() {
        [one] => one.get("id")?.as_str().map(str::to_string),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn documented_families_are_declared_and_the_rest_unknown() {
        let yes = Cap::Declared(true);
        for model in [
            "claude-3-haiku-20240307",
            "claude-sonnet-4-6",
            "claude-opus-5-5",
        ] {
            assert_eq!(anthropic_vision(model), yes, "{model}");
        }
        for model in [
            "gpt-4o",
            "gpt-4o-mini",
            "gpt-4.1",
            "gpt-5-mini",
            "o3",
            "gpt-4-turbo",
        ] {
            assert_eq!(openai_vision(model), yes, "{model}");
        }
        for model in ["gemini-2.5-flash", "gemini-3-pro", "gemma-3-4b-it"] {
            assert_eq!(gemini_vision(model), yes, "{model}");
        }
        assert_eq!(gemini_vision("gemma-3-1b-it"), Cap::Declared(false));
        assert_eq!(qwen_vision("qwen3-vl-plus"), yes);
        for cap in [
            anthropic_vision("claude-2.1"),
            openai_vision("gpt-4-turbo-preview"),
            openai_vision("gpt-4o-audio-preview"),
            openai_vision("o3-mini"),
            openai_vision("supervision-coder"),
            qwen_vision("qwen3-coder-next"),
            gemini_vision("supervision"),
        ] {
            assert_eq!(cap, Cap::Unknown);
        }
    }

    #[test]
    fn the_users_answer_comes_first() {
        let no = ImageSettings {
            vision: Some(false),
            image_tokens: None,
        };
        assert_eq!(no.vision_or(Cap::Declared(true)), Cap::Declared(false));
        assert_eq!(no.vision_or(Cap::Detected(true)), Cap::Declared(false));
        let unset = ImageSettings::default();
        assert_eq!(unset.vision_or(Cap::Detected(true)), Cap::Detected(true));
    }

    #[test]
    fn cloud_tags() {
        for model in ["gpt-oss:120b-cloud", "glm-5:cloud", "x/y:CLOUD"] {
            assert!(has_cloud_tag(model), "{model}");
        }
        for model in ["cloud", "nextcloud:7b", "a:cloudy", "qwen3:8b"] {
            assert!(!has_cloud_tag(model), "{model}");
        }
    }

    #[test]
    fn descriptions_are_read_and_gaps_stay_unknown() {
        let shown = from_show(&json!({"capabilities": ["completion", "vision"]}));
        assert_eq!(
            (shown.vision, shown.relay),
            (Cap::Detected(true), Relay::No)
        );
        let shown = from_show(&json!({
            "capabilities": ["completion"], "remote_host": "https://ollama.com:443"
        }));
        assert_eq!(
            (shown.vision, shown.relay),
            (Cap::Detected(false), Relay::Yes)
        );
        assert_eq!(from_show(&json!({})).vision, Cap::Unknown);

        assert_eq!(
            vision_from_props(&json!({"modalities": {"vision": false}})),
            Cap::Detected(false)
        );
        assert_eq!(vision_from_props(&json!({})), Cap::Unknown);
        let models = json!({"data": [
            {"id": "a", "architecture": {"input_modalities": ["text", "image"]}},
            {"id": "b", "architecture": {"input_modalities": ["text"]}},
            {"id": "c"},
        ]});
        assert_eq!(vision_from_models(&models, "a"), Cap::Detected(true));
        assert_eq!(vision_from_models(&models, "b"), Cap::Detected(false));
        assert_eq!(vision_from_models(&models, "c"), Cap::Unknown);
        assert_eq!(vision_from_models(&models, "d"), Cap::Unknown);
    }

    #[test]
    fn a_shown_endpoint_holds_no_credentials() {
        assert_eq!(
            display_endpoint("http://me:pw@localhost:8080/v1/chat/completions?key=1"),
            "http://localhost:8080/v1/chat/completions"
        );
    }
}
