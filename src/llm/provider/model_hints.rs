//! Shared heuristics for guessing model capabilities from their name.
//!
//! A hint only, shown when the user is asked whether a model reads images. It
//! is wrong both ways (`supervision-coder` contains "vision"), so nothing is
//! ever decided on it: see `Provider::vision`.

/// Returns `true` if `model_name` looks like a vision-capable model, based on
/// a case-insensitive substring match against known model families.
pub fn is_vision_model(model_name: &str) -> bool {
    let model_lc = model_name.to_lowercase();
    const VISION_PATTERNS: &[&str] = &[
        "llava",
        "vision",
        "minicpm-v",
        "bakllava",
        "moondream",
        "cogvlm",
        "qwen-vl",
        "qwenvl",
        "internvl",
        "phi-3-vision",
        "phi3-vision",
        "idefics",
        "gemma3",
        "gemma4",
        "llama4",
        "pixtral",
        "-vl",
    ];
    VISION_PATTERNS.iter().any(|p| model_lc.contains(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_known_vision_models() {
        assert!(is_vision_model("llava:13b"));
        assert!(is_vision_model("llama3.2-vision:11b-instruct-fp16"));
        assert!(is_vision_model("MiniCPM-V-2.6"));
        assert!(is_vision_model("gemma4:26b"));
    }

    #[test]
    fn rejects_non_vision_models() {
        assert!(!is_vision_model("llama3.2:8b"));
        assert!(!is_vision_model(""));
    }
}
