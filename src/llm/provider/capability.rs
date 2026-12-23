//! Capabilities that carry their provenance (Strata spec v1.6 §10, FR-20).
//!
//! A capability is never just `true` or `false`: it says where the answer
//! came from, and `Unknown` stays unknown. Results are bound to a
//! [`Fingerprint`] of the runtime and model; when it changes, what was
//! learned from the old one is forgotten instead of carried over.
//!
//! Nothing here changes how a request is built: the integration offers tools
//! and parses replies the same way whatever these say. They are reported by
//! the doctor (with warnings for a negative) and kept for later use. Nothing
//! is persisted (that is Appendix B.2).

use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

/// One capability and the evidence for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(tag = "source", content = "value", rename_all = "snake_case")]
pub enum Cap {
    /// No evidence. Never treated as yes or no.
    #[default]
    Unknown,
    /// Read from the server's own description (`/props`, `/v1/models`,
    /// `chat_template_caps`). A hint: a template can claim more than the
    /// model does reliably.
    Detected(bool),
    /// Stated by documentation or by the user's configuration.
    Declared(bool),
    /// Observed by a deterministic check against this runtime, model and
    /// version (the fingerprint it is bound to).
    Verified(bool),
}

impl Cap {
    /// The answer, if there is one.
    pub fn value(self) -> Option<bool> {
        match self {
            Cap::Unknown => None,
            Cap::Detected(v) | Cap::Declared(v) | Cap::Verified(v) => Some(v),
        }
    }

    fn rank(self) -> u8 {
        match self {
            Cap::Unknown => 0,
            Cap::Detected(_) => 1,
            Cap::Declared(_) => 2,
            Cap::Verified(_) => 3,
        }
    }

    /// Combine with further evidence. The stronger source wins (Verified,
    /// then Declared, then Detected, then Unknown), so a verified "no" is
    /// never overridden by a detected or declared "yes". At equal strength
    /// the evidence already held is kept: a second detection does not
    /// silently flip the first.
    #[must_use]
    pub fn merge(self, other: Cap) -> Cap {
        if other.rank() > self.rank() {
            other
        } else {
            self
        }
    }

    /// Short text for the doctor: `yes (detected)`, `unknown`, …
    pub fn label(self) -> String {
        let source = match self {
            Cap::Unknown => return "unknown".to_string(),
            Cap::Detected(_) => "detected",
            Cap::Declared(_) => "declared",
            Cap::Verified(_) => "verified",
        };
        let value = if self.value() == Some(true) {
            "yes"
        } else {
            "no"
        };
        format!("{value} ({source})")
    }
}

/// What a capability result is bound to (spec §10.2). Two fingerprints that
/// differ in any known part describe different setups.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Fingerprint {
    /// Engine version (`build_info` in `/props`).
    pub engine_version: Option<String>,
    /// Model identifier from the models listing.
    pub model: Option<String>,
    /// File name of the model, without its directories (`model_path`):
    /// names the pack and quantization, never a home path.
    pub model_file: Option<String>,
    /// First 16 hex digits of the SHA-256 of the chat template.
    pub chat_template: Option<String>,
    /// Runtime settings that change tool behaviour (for Strata,
    /// `tool_call_recovery`), when the server reports them.
    pub settings: Option<String>,
}

impl Fingerprint {
    /// Read what `/props` reports.
    pub fn from_props(props: &Value) -> Self {
        let text = |key: &str| {
            props
                .get(key)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
        };
        let model_file = text("model_path").map(|path| {
            path.rsplit(['/', '\\'])
                .next()
                .unwrap_or(path)
                .chars()
                .take(200)
                .collect()
        });
        let chat_template = text("chat_template").map(|t| {
            let digest = Sha256::digest(t.as_bytes());
            digest[..8].iter().map(|b| format!("{b:02x}")).collect()
        });
        let settings = props
            .get("tool_call_recovery")
            .filter(|v| !v.is_null())
            .map(|v| format!("tool_call_recovery={v}"));
        Fingerprint {
            engine_version: crate::llm::provider::openai_compatible::server_version_from_props(
                props,
            ),
            model: None,
            model_file,
            chat_template,
            settings,
        }
    }

    /// Whether this names a setup at all (an engine version or a model).
    pub fn is_known(&self) -> bool {
        self.engine_version.is_some() || self.model.is_some() || self.model_file.is_some()
    }
}

/// What the loaded model's chat template can represent (spec §10.3). Hints:
/// whether the model does it reliably is a separate, verified question, and
/// parallel calls being representable does not make Crustly run them
/// concurrently.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct ModelCapabilities {
    /// Tool definitions reach the model through the template.
    pub tools: Cap,
    /// The template can render the model's tool calls.
    pub tool_calls: Cap,
    pub tool_responses: Cap,
    pub parallel_tool_calls: Cap,
    pub system_role: Cap,
    /// The model reads images.
    pub vision: Cap,
}

/// What the server accepts, independent of the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct RuntimeCapabilities {
    /// A Chat Completions request was answered.
    pub chat_completions: Cap,
}

/// The capabilities of one endpoint, bound to a fingerprint.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Capabilities {
    pub fingerprint: Fingerprint,
    pub runtime: RuntimeCapabilities,
    pub model: ModelCapabilities,
}

fn reset_unless_declared(cap: &mut Cap) {
    if !matches!(cap, Cap::Declared(_)) {
        *cap = Cap::Unknown;
    }
}

impl Capabilities {
    /// Read `chat_template_caps` and the fingerprint from `/props`. A
    /// missing or non-boolean field stays unknown.
    pub fn detect_from_props(props: &Value, model: Option<&str>) -> Self {
        let caps = props.get("chat_template_caps");
        let detected = |key: &str| {
            caps.and_then(|c| c.get(key))
                .and_then(Value::as_bool)
                .map_or(Cap::Unknown, Cap::Detected)
        };
        let mut fingerprint = Fingerprint::from_props(props);
        fingerprint.model = model.map(str::to_string);
        Capabilities {
            fingerprint,
            runtime: RuntimeCapabilities::default(),
            model: ModelCapabilities {
                tools: detected("supports_tools"),
                tool_calls: detected("supports_tool_calls"),
                tool_responses: detected("supports_tool_responses"),
                parallel_tool_calls: detected("supports_parallel_tool_calls"),
                system_role: detected("supports_system_role"),
                vision: super::vision::vision_from_props(props),
            },
        }
    }

    /// Move to another fingerprint. If it differs, everything detected or
    /// verified for the old one becomes unknown; declarations stay (they do
    /// not come from the runtime). Returns whether anything was reset.
    pub fn rebind(&mut self, fingerprint: Fingerprint) -> bool {
        if fingerprint == self.fingerprint {
            return false;
        }
        self.fingerprint = fingerprint;
        reset_unless_declared(&mut self.runtime.chat_completions);
        let m = &mut self.model;
        for cap in [
            &mut m.tools,
            &mut m.tool_calls,
            &mut m.tool_responses,
            &mut m.parallel_tool_calls,
            &mut m.system_role,
            &mut m.vision,
        ] {
            reset_unless_declared(cap);
        }
        true
    }

    /// Whether any capability is known.
    pub fn any_known(&self) -> bool {
        let m = &self.model;
        [
            self.runtime.chat_completions,
            m.tools,
            m.tool_calls,
            m.tool_responses,
            m.parallel_tool_calls,
            m.system_role,
            m.vision,
        ]
        .iter()
        .any(|c| c.value().is_some())
    }

    /// One line for the doctor.
    pub fn summary(&self) -> String {
        let m = &self.model;
        format!(
            "tools {}, tool calls {}, parallel calls {}, system role {}, images {}",
            m.tools.label(),
            m.tool_calls.label(),
            m.parallel_tool_calls.label(),
            m.system_role.label(),
            m.vision.label()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn unknown_is_neither_yes_nor_no() {
        assert_eq!(Cap::Unknown.value(), None);
        assert_eq!(Cap::default(), Cap::Unknown);
        assert_eq!(Cap::Unknown.label(), "unknown");
        assert_eq!(Cap::Detected(true).label(), "yes (detected)");
        assert_eq!(Cap::Verified(false).label(), "no (verified)");
    }

    #[test]
    fn stronger_evidence_wins_and_a_verified_no_stays() {
        let all = [
            Cap::Unknown,
            Cap::Detected(true),
            Cap::Detected(false),
            Cap::Declared(true),
            Cap::Declared(false),
            Cap::Verified(true),
            Cap::Verified(false),
        ];
        for a in all {
            for b in all {
                let merged = a.merge(b);
                let expected = if b.rank() > a.rank() { b } else { a };
                assert_eq!(merged, expected, "{a:?} + {b:?}");
            }
        }
        assert_eq!(
            Cap::Verified(false).merge(Cap::Declared(true)),
            Cap::Verified(false)
        );
        assert_eq!(
            Cap::Verified(false).merge(Cap::Detected(true)),
            Cap::Verified(false)
        );
        assert_eq!(
            Cap::Detected(true).merge(Cap::Verified(false)),
            Cap::Verified(false)
        );
        // Equal strength: the first evidence is kept, not flipped.
        assert_eq!(
            Cap::Detected(true).merge(Cap::Detected(false)),
            Cap::Detected(true)
        );
        assert_eq!(Cap::Detected(true).merge(Cap::Unknown), Cap::Detected(true));
    }

    #[test]
    fn template_caps_are_detected_and_missing_ones_stay_unknown() {
        let props = json!({
            "build_info": "b5000-abc",
            "model_path": "/home/someone/models/qwen3-30b-a3b-q4_k_m.gguf",
            "chat_template": "{% for m in messages %}{{ m.content }}{% endfor %}",
            "modalities": {"vision": true, "audio": false},
            "chat_template_caps": {
                "supports_tools": true,
                "supports_parallel_tool_calls": false,
                "supports_system_role": "yes"
            }
        });
        let caps = Capabilities::detect_from_props(&props, Some("qwen3"));
        assert_eq!(caps.model.tools, Cap::Detected(true));
        assert_eq!(caps.model.parallel_tool_calls, Cap::Detected(false));
        assert_eq!(caps.model.tool_calls, Cap::Unknown);
        assert_eq!(caps.model.vision, Cap::Detected(true));
        // Not a boolean: unknown, not true.
        assert_eq!(caps.model.system_role, Cap::Unknown);
        assert_eq!(caps.runtime.chat_completions, Cap::Unknown);
        assert!(caps.any_known());

        let f = &caps.fingerprint;
        assert_eq!(f.engine_version.as_deref(), Some("b5000-abc"));
        assert_eq!(f.model.as_deref(), Some("qwen3"));
        // The file name only: no home path.
        assert_eq!(f.model_file.as_deref(), Some("qwen3-30b-a3b-q4_k_m.gguf"));
        assert_eq!(f.chat_template.as_ref().map(String::len), Some(16));
        assert!(!serde_json::to_string(&caps).unwrap().contains("someone"));

        let windows = Fingerprint::from_props(&json!({"model_path": "C:\\Users\\x\\m.gguf"}));
        assert_eq!(windows.model_file.as_deref(), Some("m.gguf"));
    }

    #[test]
    fn a_server_without_template_caps_knows_nothing() {
        let caps = Capabilities::detect_from_props(&json!({}), None);
        assert!(!caps.any_known());
        assert!(!caps.fingerprint.is_known());
        assert_eq!(
            caps.summary(),
            "tools unknown, tool calls unknown, parallel calls unknown, system role unknown, \
             images unknown"
        );
    }

    #[test]
    fn a_new_fingerprint_forgets_what_the_old_one_taught() {
        let props = json!({"build_info": "b1", "chat_template_caps": {"supports_tools": true}});
        let mut caps = Capabilities::detect_from_props(&props, Some("m"));
        caps.runtime.chat_completions = Cap::Verified(true);
        caps.model.system_role = Cap::Declared(true);
        caps.model.vision = Cap::Verified(true);

        let same = caps.fingerprint.clone();
        assert!(!caps.rebind(same));
        assert_eq!(caps.model.tools, Cap::Detected(true));

        let mut upgraded = caps.fingerprint.clone();
        upgraded.engine_version = Some("b2".to_string());
        assert!(caps.rebind(upgraded));
        assert_eq!(caps.model.tools, Cap::Unknown);
        assert_eq!(caps.model.vision, Cap::Unknown);
        assert_eq!(caps.runtime.chat_completions, Cap::Unknown);
        assert_eq!(caps.model.system_role, Cap::Declared(true));
    }

    #[test]
    fn caps_serialize_with_their_source() {
        assert_eq!(
            serde_json::to_value(Cap::Detected(true)).unwrap(),
            json!({"source": "detected", "value": true})
        );
        assert_eq!(
            serde_json::to_value(Cap::Unknown).unwrap(),
            json!({"source": "unknown"})
        );
    }

    #[test]
    fn tool_call_recovery_is_part_of_the_fingerprint() {
        let a = Fingerprint::from_props(&json!({"build_info": "b1", "tool_call_recovery": true}));
        let b = Fingerprint::from_props(&json!({"build_info": "b1", "tool_call_recovery": false}));
        assert_ne!(a, b);
        assert_eq!(a.settings.as_deref(), Some("tool_call_recovery=true"));
    }
}
