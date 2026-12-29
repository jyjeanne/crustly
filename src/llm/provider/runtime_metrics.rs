//! Runtime metrics of an OpenAI-compatible server (Strata spec v1.6 §12.3,
//! FR-19, P2).
//!
//! Read only on demand by `crustly openai-compatible metrics`, never on the
//! inference path: nothing polls by default, nothing is fetched before a
//! generation, and a failure here cannot reach a request (AC-20). OQ-14 is
//! answered "external": a separate command, not part of the agent loop.
//!
//! Rules: a missing metric is unknown, never zero; Strata's `hit_rate` is the
//! share of expert lookups served from VRAM and is never shown as a
//! prompt-cache hit rate; the prompt-prefix cache comes only from the
//! vLLM-style `prefix_cache` counters. Metric names and units are [V].

use reqwest::Url;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::time::Duration;

/// What the server reported; `None` is unknown.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct RuntimeMetrics {
    /// Generation speed right now (`live_tok_s`).
    pub live_tokens_per_second: Option<f64>,
    /// Share of expert lookups served from VRAM (`last_hit_rate`,
    /// `hit_rate`). Not a prompt-cache hit rate.
    pub expert_vram_hit_rate: Option<f64>,
    /// Prompt-prefix cache hits / queries (`vllm:prefix_cache_*`), or a
    /// reported `prefix_cache_hit_rate`.
    pub prefix_cache_hit_rate: Option<f64>,
    /// GPU utilization as reported (`gpu_util`); unit not converted.
    pub gpu_utilization: Option<f64>,
    pub ram_used_bytes: Option<u64>,
    pub vram_used_bytes: Option<u64>,
    /// Every numeric value seen, by name (labels dropped), for the JSON
    /// output: names and numbers only.
    pub all: BTreeMap<String, f64>,
}

/// The last segment of a metric name: `strata:live_tok_s`, `strata_live_tok_s`
/// (only for the `strata_` prefix), `gpu.live_tok_s` → `live_tok_s`.
fn base_name(name: &str) -> &str {
    let name = name.rsplit([':', '.']).next().unwrap_or(name);
    name.strip_prefix("strata_").unwrap_or(name)
}

impl RuntimeMetrics {
    fn from_samples(all: BTreeMap<String, f64>) -> Self {
        let find = |names: &[&str]| {
            all.iter()
                .find(|(k, _)| names.contains(&base_name(k)))
                .map(|(_, v)| *v)
        };
        let bytes = |names: &[&str]| find(names).filter(|v| *v >= 0.0).map(|v| v as u64);
        let hits = find(&["prefix_cache_hits_total", "prefix_cache_hits"]);
        let queries = find(&["prefix_cache_queries_total", "prefix_cache_queries"]);
        let prefix = match (hits, queries) {
            (Some(h), Some(q)) if q > 0.0 && h >= 0.0 && h <= q => Some(h / q),
            _ => find(&["prefix_cache_hit_rate", "gpu_prefix_cache_hit_rate"]),
        };
        RuntimeMetrics {
            live_tokens_per_second: find(&["live_tok_s", "live_tokens_per_second"])
                .filter(|v| *v >= 0.0),
            expert_vram_hit_rate: find(&["last_hit_rate", "hit_rate"]),
            prefix_cache_hit_rate: prefix,
            gpu_utilization: find(&["gpu_util", "gpu_utilization"]),
            ram_used_bytes: bytes(&["ram_used_bytes"]),
            vram_used_bytes: bytes(&["vram_used_bytes"]),
            all,
        }
    }

    /// The JSON form (`GET /metrics`): numeric leaves at any depth, named
    /// by their path (`a.b`). Strings, booleans and non-finite numbers are
    /// skipped.
    pub fn from_json(value: &Value) -> Self {
        fn walk(prefix: &str, value: &Value, out: &mut BTreeMap<String, f64>, depth: usize) {
            if depth > 6 {
                return;
            }
            match value {
                Value::Number(n) => {
                    if let Some(v) = n.as_f64().filter(|v| v.is_finite()) {
                        out.entry(prefix.to_string()).or_insert(v);
                    }
                }
                Value::Object(map) => {
                    for (k, v) in map {
                        let name = if prefix.is_empty() {
                            k.clone()
                        } else {
                            format!("{prefix}.{k}")
                        };
                        walk(&name, v, out, depth + 1);
                    }
                }
                _ => {}
            }
        }
        let mut all = BTreeMap::new();
        walk("", value, &mut all, 0);
        Self::from_samples(all)
    }

    /// The Prometheus text form. For a name with several label sets the
    /// sample without labels wins, else counters (`*_total`, `*_hits`,
    /// `*_queries`) are summed and gauges keep the first sample.
    pub fn from_prometheus(text: &str) -> Self {
        let mut plain: BTreeMap<String, f64> = BTreeMap::new();
        let mut labelled: BTreeMap<String, Vec<f64>> = BTreeMap::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (name, rest, has_labels) = match line.find('{') {
                Some(open) => match line[open..].find('}') {
                    Some(close) => (&line[..open], &line[open + close + 1..], true),
                    None => continue,
                },
                None => match line.split_once(char::is_whitespace) {
                    Some((n, r)) => (n, r, false),
                    None => continue,
                },
            };
            let Some(value) = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse::<f64>().ok())
                .filter(|v| v.is_finite())
            else {
                continue;
            };
            let name = name.trim().to_string();
            if has_labels {
                labelled.entry(name).or_default().push(value);
            } else {
                plain.entry(name).or_insert(value);
            }
        }
        for (name, values) in labelled {
            if plain.contains_key(&name) {
                continue;
            }
            let counter = ["_total", "_hits", "_queries"]
                .iter()
                .any(|s| name.ends_with(s));
            let value = if counter {
                values.iter().sum()
            } else {
                values[0]
            };
            plain.insert(name, value);
        }
        Self::from_samples(plain)
    }

    /// Fill what `self` does not know from `other`.
    #[must_use]
    pub fn or(mut self, other: RuntimeMetrics) -> Self {
        self.live_tokens_per_second = self.live_tokens_per_second.or(other.live_tokens_per_second);
        self.expert_vram_hit_rate = self.expert_vram_hit_rate.or(other.expert_vram_hit_rate);
        self.prefix_cache_hit_rate = self.prefix_cache_hit_rate.or(other.prefix_cache_hit_rate);
        self.gpu_utilization = self.gpu_utilization.or(other.gpu_utilization);
        self.ram_used_bytes = self.ram_used_bytes.or(other.ram_used_bytes);
        self.vram_used_bytes = self.vram_used_bytes.or(other.vram_used_bytes);
        for (k, v) in other.all {
            self.all.entry(k).or_insert(v);
        }
        self
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }
}

fn number(v: Option<f64>, unit: &str) -> String {
    v.map_or_else(|| "unknown".to_string(), |v| format!("{v:.2}{unit}"))
}

fn size(v: Option<u64>) -> String {
    match v {
        None => "unknown".to_string(),
        Some(b) if b >= 1 << 30 => format!("{:.2} GiB", b as f64 / (1u64 << 30) as f64),
        Some(b) => format!("{:.1} MiB", b as f64 / (1u64 << 20) as f64),
    }
}

impl std::fmt::Display for RuntimeMetrics {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(
            f,
            "Live generation:        {}",
            number(self.live_tokens_per_second, " tok/s")
        )?;
        writeln!(
            f,
            "Expert lookups in VRAM: {}",
            number(self.expert_vram_hit_rate, "")
        )?;
        writeln!(
            f,
            "Prompt prefix cache:    {}",
            number(self.prefix_cache_hit_rate, " hit rate")
        )?;
        writeln!(
            f,
            "GPU utilization:        {}",
            number(self.gpu_utilization, "")
        )?;
        writeln!(f, "RAM used:               {}", size(self.ram_used_bytes))?;
        write!(f, "VRAM used:              {}", size(self.vram_used_bytes))
    }
}

/// Why metrics could not be read. Carries a status or a transport reason,
/// never a body or the key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetricsUnavailable(pub String);

impl std::fmt::Display for MetricsUnavailable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "metrics unavailable: {}", self.0)
    }
}

async fn get_text(
    client: &reqwest::Client,
    url: Url,
    accept: &str,
    api_key: Option<&str>,
) -> Result<String, String> {
    let mut request = client.get(url).header(reqwest::header::ACCEPT, accept);
    if let Some(key) = api_key {
        request = request.bearer_auth(key);
    }
    match request.send().await {
        Ok(r) if r.status().is_success() => r.text().await.map_err(|e| e.without_url().to_string()),
        Ok(r) => Err(format!("HTTP {}", r.status().as_u16())),
        Err(e) => Err(super::openai_compatible::describe_transport_error(&e)),
    }
}

/// Read `GET /metrics` next to `endpoint`, in JSON and in the Prometheus
/// form, and combine them. Two GETs, on demand only.
pub async fn fetch(
    endpoint: &Url,
    api_key: Option<&str>,
    timeout: Duration,
) -> Result<RuntimeMetrics, MetricsUnavailable> {
    let client = crate::utils::http::build(|builder| {
        builder
            .connect_timeout(timeout)
            .timeout(timeout)
            .redirect(reqwest::redirect::Policy::none())
    })
    .map_err(|e| MetricsUnavailable(e.without_url().to_string()))?;
    let url = super::openai_compatible::root_url(endpoint, "/metrics");
    let parse = |body: &str| match serde_json::from_str::<Value>(body) {
        Ok(v) => RuntimeMetrics::from_json(&v),
        Err(_) => RuntimeMetrics::from_prometheus(body),
    };
    let json = get_text(&client, url.clone(), "application/json", api_key).await;
    let text = get_text(&client, url, "text/plain", api_key).await;
    match (json, text) {
        (Err(a), Err(_)) => Err(MetricsUnavailable(a)),
        (Ok(a), Ok(b)) => Ok(parse(&a).or(parse(&b))),
        (Ok(a), Err(_)) | (Err(_), Ok(a)) => Ok(parse(&a)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn json_metrics_are_read_by_name_at_any_depth() {
        let m = RuntimeMetrics::from_json(&json!({
            "strata": {"live_tok_s": 41.5, "last_hit_rate": 0.87},
            "system": {"gpu_util": 63, "ram_used_bytes": 3_221_225_472u64},
            "model": "not a number",
            "nan_like": null
        }));
        assert_eq!(m.live_tokens_per_second, Some(41.5));
        assert_eq!(m.expert_vram_hit_rate, Some(0.87));
        assert_eq!(m.gpu_utilization, Some(63.0));
        assert_eq!(m.ram_used_bytes, Some(3_221_225_472));
        // `hit_rate` never becomes the prompt-cache rate.
        assert_eq!(m.prefix_cache_hit_rate, None);
        assert_eq!(m.all.len(), 4);
    }

    #[test]
    fn missing_metrics_are_unknown_never_zero() {
        let m = RuntimeMetrics::from_json(&json!({}));
        assert_eq!(m, RuntimeMetrics::default());
        assert!(m.is_empty());
        let text = m.to_string();
        assert_eq!(text.matches("unknown").count(), 6, "{text}");
        assert!(!text.contains("0.00"));
    }

    #[test]
    fn prometheus_text_is_parsed_with_labels_comments_and_counters() {
        let text = "\
# HELP strata:live_tok_s Live tokens per second
# TYPE strata:live_tok_s gauge
strata:live_tok_s 12.5
strata:last_hit_rate{layer=\"all\"} 0.75
strata:gpu_util{gpu=\"0\"} 40
strata:gpu_util{gpu=\"1\"} 60
vllm:prefix_cache_hits_total{model=\"a\"} 30
vllm:prefix_cache_hits_total{model=\"b\"} 10
vllm:prefix_cache_queries_total{model=\"a\"} 50
vllm:prefix_cache_queries_total{model=\"b\"} 50
strata:vram_used_bytes 1048576 1700000000000
broken_line
also{broken 1
weird_value NaN
";
        let m = RuntimeMetrics::from_prometheus(text);
        assert_eq!(m.live_tokens_per_second, Some(12.5));
        assert_eq!(m.expert_vram_hit_rate, Some(0.75));
        // A gauge per device keeps the first sample instead of a sum.
        assert_eq!(m.gpu_utilization, Some(40.0));
        assert_eq!(m.prefix_cache_hit_rate, Some(0.4));
        assert_eq!(m.vram_used_bytes, Some(1_048_576));
        assert!(!m.all.contains_key("weird_value"));
        assert!(!m.all.contains_key("broken_line"));
    }

    #[test]
    fn impossible_prefix_counters_are_ignored() {
        let m = RuntimeMetrics::from_prometheus(
            "vllm:prefix_cache_hits_total 5\nvllm:prefix_cache_queries_total 0\n",
        );
        assert_eq!(m.prefix_cache_hit_rate, None);
        let m = RuntimeMetrics::from_prometheus(
            "vllm:prefix_cache_hits_total 9\nvllm:prefix_cache_queries_total 3\n",
        );
        assert_eq!(m.prefix_cache_hit_rate, None);
    }

    #[test]
    fn the_two_forms_are_combined_first_one_wins() {
        let json = RuntimeMetrics::from_json(&json!({"live_tok_s": 10.0}));
        let prom = RuntimeMetrics::from_prometheus("strata:live_tok_s 99\nstrata:gpu_util 5\n");
        let m = json.or(prom);
        assert_eq!(m.live_tokens_per_second, Some(10.0));
        assert_eq!(m.gpu_utilization, Some(5.0));
    }

    #[test]
    fn the_expert_hit_rate_is_never_labelled_a_cache_rate() {
        let m = RuntimeMetrics::from_json(&json!({"hit_rate": 0.9}));
        let text = m.to_string();
        let line = text.lines().find(|l| l.contains("0.90")).unwrap();
        assert!(line.starts_with("Expert lookups in VRAM"), "{line}");
        assert!(text.contains("Prompt prefix cache:    unknown"));
    }
}
