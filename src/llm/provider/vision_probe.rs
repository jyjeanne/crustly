//! The image test of `crustly openai-compatible doctor --vision`: a picture
//! of a random number, drawn on the spot, and the question of which number it
//! shows. It holds nothing from the user or the project, and only that
//! command sends it.

use super::capability::Cap;
use super::openai_compatible::{
    describe_transport_error, error_message_from_body, sanitize_server_message, Diagnosis,
    DoctorTarget,
};
use base64::Engine as _;
use serde_json::{json, Value};

/// How the image test went.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum VisionProbe {
    #[default]
    NotExecuted,
    /// The model read the number.
    Read,
    /// It answered something else. That proves nothing about the server.
    Misread,
    /// The server does not take images.
    Rejected(String),
    /// The test could not be completed.
    Failed(String),
}

impl VisionProbe {
    /// For the doctor's JSON output.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::NotExecuted => "not_executed",
            Self::Read => "read",
            Self::Misread => "misread",
            Self::Rejected(_) => "rejected",
            Self::Failed(_) => "failed",
        }
    }
}

impl std::fmt::Display for VisionProbe {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotExecuted => write!(f, "not executed (use --vision)"),
            Self::Read => write!(
                f,
                "successful (set vision = true for this instance to stop being asked)"
            ),
            Self::Misread => write!(f, "inconclusive (the model gave another number)"),
            Self::Rejected(why) => write!(f, "the server refused the image ({why})"),
            Self::Failed(why) => write!(f, "failed ({why})"),
        }
    }
}

/// Send the test image to `target` and record the result in `diagnosis`.
pub async fn run(target: &DoctorTarget, diagnosis: &mut Diagnosis) {
    // Never repeated from one run to the next, so it cannot be guessed.
    let number = 100 + (uuid::Uuid::new_v4().as_u128() % 900) as u16;
    diagnosis.vision_probe = ask(target, number).await;
    let vision = &mut diagnosis.capabilities.model.vision;
    match diagnosis.vision_probe {
        VisionProbe::Read => *vision = vision.merge(Cap::Verified(true)),
        VisionProbe::Rejected(_) => *vision = vision.merge(Cap::Verified(false)),
        _ => {}
    }
}

async fn ask(target: &DoctorTarget, number: u16) -> VisionProbe {
    let image = match picture_of(number) {
        Ok(image) => base64::engine::general_purpose::STANDARD.encode(image),
        Err(e) => return VisionProbe::Failed(e.to_string()),
    };
    let body = json!({
        "model": target.label,
        "messages": [{"role": "user", "content": [
            {"type": "image_url", "image_url": {"url": format!("data:image/png;base64,{image}")}},
            {"type": "text", "text": "Which three-digit number does this image show? Reply with \
                                      the number only."},
        ]}],
        // Room for a model that thinks first.
        "max_tokens": 1024,
        "stream": false,
    });
    let client = match crate::utils::http::build(|builder| {
        builder
            .connect_timeout(target.timeouts.connect)
            .redirect(reqwest::redirect::Policy::none())
    }) {
        Ok(client) => client,
        Err(e) => return VisionProbe::Failed(describe_transport_error(&e)),
    };
    let mut request = client
        .post(target.endpoint.clone())
        .timeout(target.timeouts.response_headers)
        .json(&body);
    if let Some(key) = &target.api_key {
        request = request.bearer_auth(key);
    }
    let response = match request.send().await {
        Ok(response) => response,
        Err(e) => return VisionProbe::Failed(describe_transport_error(&e)),
    };
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    if status.is_success() {
        let answer = serde_json::from_str::<Value>(&text).ok().and_then(|reply| {
            let content = reply.pointer("/choices/0/message/content")?;
            content.as_str().map(str::to_string)
        });
        return match answer {
            Some(answer) if says(&answer, number) => VisionProbe::Read,
            Some(_) => VisionProbe::Misread,
            None => VisionProbe::Failed("the reply has no text".to_string()),
        };
    }
    let message = sanitize_server_message(
        &error_message_from_body(&text).unwrap_or_default(),
        target.api_key.as_deref(),
    );
    let why = format!("HTTP {}: {message}", status.as_u16());
    if is_about_images(&message) {
        VisionProbe::Rejected(why)
    } else {
        VisionProbe::Failed(why)
    }
}

/// Whether `answer` names `number` and no other of three digits.
fn says(answer: &str, number: u16) -> bool {
    let mut numbers = answer
        .split(|c: char| !c.is_ascii_digit())
        .filter(|run| run.len() == 3)
        .peekable();
    numbers.peek().is_some() && numbers.all(|run| run == number.to_string())
}

/// Whether an error is about the image and not about something else, such as
/// a busy server.
fn is_about_images(message: &str) -> bool {
    let message = message.to_ascii_lowercase();
    ["image", "vision", "multimodal", "mmproj"]
        .iter()
        .any(|word| message.contains(word))
}

/// `number` in the segments of a digital clock, black on white, as a PNG.
fn picture_of(number: u16) -> image::ImageResult<Vec<u8>> {
    // Lit segments: top, top right, bottom right, bottom, bottom left, top
    // left, middle.
    const DIGITS: [[u8; 7]; 10] = [
        [1, 1, 1, 1, 1, 1, 0],
        [0, 1, 1, 0, 0, 0, 0],
        [1, 1, 0, 1, 1, 0, 1],
        [1, 1, 1, 1, 0, 0, 1],
        [0, 1, 1, 0, 0, 1, 1],
        [1, 0, 1, 1, 0, 1, 1],
        [1, 0, 1, 1, 1, 1, 1],
        [1, 1, 1, 0, 0, 0, 0],
        [1, 1, 1, 1, 1, 1, 1],
        [1, 1, 1, 1, 0, 1, 1],
    ];
    // x, y, width and height of each segment in a 80 × 150 digit.
    const SEGMENTS: [[u32; 4]; 7] = [
        [0, 0, 80, 14],
        [66, 0, 14, 82],
        [66, 68, 14, 82],
        [0, 136, 80, 14],
        [0, 68, 14, 82],
        [0, 0, 14, 82],
        [0, 68, 80, 14],
    ];
    let mut picture = image::GrayImage::from_pixel(448, 256, image::Luma([255]));
    for (place, digit) in number.to_string().bytes().enumerate() {
        let left = 64 + 120 * place as u32;
        let lit = DIGITS[usize::from(digit - b'0')];
        for ([x, y, width, height], _) in SEGMENTS.iter().zip(lit).filter(|(_, on)| *on == 1) {
            for dx in 0..*width {
                for dy in 0..*height {
                    picture.put_pixel(left + x + dx, 53 + y + dy, image::Luma([0]));
                }
            }
        }
    }
    let mut bytes = std::io::Cursor::new(Vec::new());
    picture.write_to(&mut bytes, image::ImageFormat::Png)?;
    Ok(bytes.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_right_number_counts() {
        assert!(says("407", 407));
        assert!(says("The image shows **407**.", 407));
        assert!(!says("It is 407 or 401.", 407));
        assert!(!says("4071", 407));
        assert!(!says("I see no image.", 407));
    }

    #[test]
    fn each_number_has_its_own_picture() {
        let picture = |n| picture_of(n).unwrap();
        assert_ne!(picture(380), picture(388));
        let decoded = image::load_from_memory(&picture(123)).unwrap().to_luma8();
        assert_eq!(decoded.dimensions(), (448, 256));
        // The 1 has no segment on its left.
        assert_eq!(decoded.get_pixel(64, 60).0, [255]);
        assert_eq!(decoded.get_pixel(64 + 70, 60).0, [0]);
    }

    /// The proof that images reach a real model, through the request each
    /// provider builds. Uses your own configuration and keys:
    ///
    /// ```bash
    /// CRUSTLY_TEST_VISION_PROVIDERS=anthropic,ollama,strata \
    ///   cargo test --features ollama --lib -- --ignored real_models_read_a_picture --nocapture
    /// ```
    ///
    /// `ollama=llava` names another model than the configured one.
    #[tokio::test]
    #[ignore = "needs CRUSTLY_TEST_VISION_PROVIDERS and those providers"]
    async fn real_models_read_a_picture() {
        use crate::llm::provider::{ContentBlock, ImageSource, LLMRequest, Message, Role};

        let names = std::env::var("CRUSTLY_TEST_VISION_PROVIDERS")
            .expect("CRUSTLY_TEST_VISION_PROVIDERS names the providers to test");
        let config = crate::config::Config::load().unwrap();
        let mut failed = Vec::new();
        for name in names.split(',').map(str::trim) {
            let (name, model) = match name.split_once('=') {
                Some((name, model)) => (name, Some(model.to_string())),
                None => (name, None),
            };
            let provider = crate::llm::provider::factory::create_named_provider(&config, name)
                .unwrap_or_else(|e| panic!("{name}: {e:#}"));
            let model = model.unwrap_or_else(|| provider.default_model().to_string());
            let number = 100 + (uuid::Uuid::new_v4().as_u128() % 900) as u16;
            let picture = picture_of(number).unwrap();
            let question = Message {
                role: Role::User,
                content: vec![
                    ContentBlock::Image {
                        source: ImageSource::Base64 {
                            media_type: "image/png".to_string(),
                            data: base64::engine::general_purpose::STANDARD.encode(picture),
                        },
                    },
                    ContentBlock::Text {
                        text: "Which three-digit number does this image show? Reply with the \
                               number only."
                            .to_string(),
                    },
                ],
            };
            let request = LLMRequest::new(model.clone(), vec![question]).with_max_tokens(1024);
            let answer = match provider.complete(request).await {
                Ok(reply) => reply
                    .content
                    .iter()
                    .filter_map(|block| match block {
                        ContentBlock::Text { text } => Some(text.as_str()),
                        _ => None,
                    })
                    .collect::<String>(),
                Err(e) => format!("error: {e}"),
            };
            let read = says(&answer, number);
            println!("{name} ({model}): shown {number}, answered {answer:?}, read: {read}");
            if !read {
                failed.push(name.to_string());
            }
        }
        assert!(failed.is_empty(), "did not read the picture: {failed:?}");
    }
}
