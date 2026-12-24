//! The rules on which images are sent (docs/guides/IMAGES_GUIDE.md), first on
//! their own, then through whole requests to scripted models.

use super::*;
use crate::attachments::image::tests::png;
use crate::attachments::PendingAttachment;
use crate::llm::agent::error::AgentError;
use crate::llm::agent::service::{AgentResponse, AgentService, Fallback, RequestOptions};
use crate::llm::agent::test_support::{context, read, session, tools, Say, Scripted};
use crate::llm::provider::Role;
use crate::services::{MessageService, ServiceContext};
use std::sync::atomic::Ordering;
use std::sync::Arc;

const YES: Cap = Cap::Declared(true);
const NO: Cap = Cap::Detected(false);
const REMOTE: Destination = Destination::Remote(Remote::Provider);

fn image(number: u32, width: u32, height: u32) -> AttachmentRef {
    AttachmentRef {
        id: Uuid::new_v4(),
        number,
        name: format!("{number}.png"),
        media_type: "image/png".to_string(),
        width,
        height,
        missing: false,
    }
}

fn target(destination: Destination, allow_images: bool, vision: Cap) -> ImageTarget {
    ImageTarget {
        key: VisionKey {
            session: Uuid::nil(),
            provider: "test".to_string(),
            endpoint: "http://localhost".to_string(),
            model: "model".to_string(),
            fingerprint: None,
        },
        destination,
        allow_images,
        vision,
        answer: None,
        fallback: false,
    }
}

fn candidate(image: &AttachmentRef, bytes: u64, current: bool) -> Candidate<'_> {
    Candidate {
        image,
        bytes: Some(bytes),
        current,
        dropped: false,
    }
}

/// AT-14: every row of the table of §4.4, for an image of the current message
/// and for one of an earlier message.
#[test]
fn the_table_of_what_is_sent() {
    use Destination::Local;
    let private = |d| Some(Refused::Private(d));
    // (destination, allow_images, vision, answer, fallback,
    //  refusal of a current image, whether an earlier one is sent)
    let rows = [
        // Permitted, and the model reads images.
        (Local, false, YES, None, false, None, true),
        (REMOTE, true, YES, None, false, None, true),
        (Local, false, Cap::Unknown, Some(true), false, None, true),
        // Permitted, but it does not, or nobody knows.
        (
            Local,
            false,
            NO,
            None,
            false,
            Some(Refused::NoVision),
            false,
        ),
        (
            Local,
            false,
            Cap::Unknown,
            None,
            false,
            Some(Refused::UnknownVision),
            false,
        ),
        (
            Local,
            false,
            Cap::Unknown,
            Some(false),
            false,
            Some(Refused::NoVision),
            false,
        ),
        // What is known wins over what the user said.
        (
            Local,
            false,
            NO,
            Some(true),
            false,
            Some(Refused::NoVision),
            false,
        ),
        (Local, false, YES, Some(false), false, None, true),
        // Not permitted, whatever the model.
        (REMOTE, false, YES, None, false, private(REMOTE), false),
        (
            REMOTE,
            false,
            Cap::Unknown,
            Some(true),
            false,
            private(REMOTE),
            false,
        ),
        // Fallback without permission: neither remote nor local.
        (REMOTE, false, YES, None, true, private(REMOTE), false),
        (Local, false, YES, None, true, private(Local), false),
        // Fallback with permission: only a model known to read images.
        (REMOTE, true, YES, None, true, None, true),
        (REMOTE, true, NO, None, true, Some(Refused::NoVision), false),
        (
            REMOTE,
            true,
            Cap::Unknown,
            Some(true),
            true,
            Some(Refused::NoVision),
            false,
        ),
    ];
    for (i, (destination, allow, vision, answer, fallback, refusal, earlier)) in
        rows.into_iter().enumerate()
    {
        let target = ImageTarget {
            answer,
            fallback,
            ..target(destination, allow, vision)
        };
        let picture = image(1, 10, 10);
        assert_eq!(
            plan_images(&[candidate(&picture, 100, true)], &target).err(),
            refusal,
            "row {i}, current"
        );
        let unsent = plan_images(&[candidate(&picture, 100, false)], &target).unwrap();
        assert_eq!(unsent.is_empty(), earlier, "row {i}, earlier");
    }
}

#[test]
fn beyond_a_limit_the_oldest_images_go_first() {
    let images: Vec<_> = (1..=25).map(|n| image(n, 10, 10)).collect();
    let mut candidates: Vec<_> = images.iter().map(|i| candidate(i, 3 * MB, false)).collect();
    candidates[24].current = true;
    let numbers = |unsent: &HashSet<Uuid>| {
        let left = images.iter().filter(|i| !unsent.contains(&i.id));
        left.map(|i| i.number).collect::<Vec<_>>()
    };

    let any = target(Destination::Local, false, YES);
    let sent = numbers(&plan_images(&candidates, &any).unwrap());
    assert_eq!(sent, (6..=25).collect::<Vec<_>>());

    // Gemini: 20 MB in all, and 3 MB are 4 in Base64.
    let mut gemini = target(REMOTE, true, YES);
    gemini.key.provider = "gemini".to_string();
    let sent = numbers(&plan_images(&candidates, &gemini).unwrap());
    assert_eq!(sent, [21, 22, 23, 24, 25]);

    // The current message is never thinned out.
    for candidate in &mut candidates[15..] {
        candidate.current = true;
    }
    assert_eq!(plan_images(&candidates, &gemini), Err(Refused::TooMany));

    // OpenAI: 30,000 patches of 32 px in one image.
    let large = image(1, 8000, 5000);
    let mut openai = gemini;
    openai.key.provider = "openai".to_string();
    assert_eq!(
        plan_images(&[candidate(&large, 1, true)], &openai),
        Err(Refused::ImageTooLarge(1))
    );
    assert_eq!(
        plan_images(&[candidate(&large, 1, false)], &openai)
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn a_missing_or_dropped_image_is_a_note_and_never_a_refusal() {
    let picture = image(1, 10, 10);
    let mut missing = candidate(&picture, 1, true);
    missing.bytes = None;
    let unsent = plan_images(&[missing], &target(Destination::Local, false, NO)).unwrap();
    assert!(unsent.contains(&picture.id));

    let mut dropped = candidate(&picture, 1, false);
    dropped.dropped = true;
    let unsent = plan_images(&[dropped], &target(Destination::Local, false, YES)).unwrap();
    assert!(unsent.contains(&picture.id));
}

#[test]
fn a_local_server_that_forwards_or_does_not_say_is_remote() {
    let destination = |relay, model| {
        let mut provider = Scripted::new(Vec::new());
        provider.relay = relay;
        image_destination(&provider, model)
    };
    assert_eq!(destination(Relay::No, "gemma3"), Destination::Local);
    assert_eq!(
        destination(Relay::Yes, "gemma3"),
        Destination::Remote(Remote::Relayed)
    );
    assert_eq!(
        destination(Relay::Unknown, "gemma3"),
        Destination::Remote(Remote::Unchecked)
    );
    // The tag alone is enough.
    assert_eq!(
        destination(Relay::No, "gpt-oss:120b-cloud"),
        Destination::Remote(Remote::Relayed)
    );
    assert_eq!(
        image_destination(&Scripted::new(Vec::new()).remote(), "gemma3"),
        REMOTE
    );
}

#[test]
fn the_token_estimate_follows_the_size() {
    let cost = ImageCost::default();
    assert_eq!(cost.tokens(&image(1, 1280, 720)), 1_196);
    assert_eq!(cost.tokens(&image(1, 1920, 1080)), 2_691);
    assert_eq!(cost.tokens(&image(1, 3840, 2160)), 10_764);

    let claude = |model| ImageCost::of(&Scripted::new(Vec::new()).named("anthropic", "m"), model);
    let screen = image(1, 3840, 2160);
    assert_eq!(claude("claude-3-5-sonnet-20241022").tokens(&screen), 1_568);
    assert_eq!(claude("claude-opus-4-7").tokens(&screen), 4_784);

    let fixed = ImageCost {
        fixed: Some(256),
        cap: None,
    };
    assert_eq!(fixed.tokens(&screen), 256);
}

/// A session whose images are stored in a temporary directory.
struct Fixture {
    context: ServiceContext,
    store: AttachmentStore,
    session: Uuid,
    dir: tempfile::TempDir,
    next: u32,
}

impl Fixture {
    async fn new() -> Self {
        let (dir, store) = crate::attachments::tests::store();
        let context = context().await.with_attachments(store.clone());
        Self {
            session: session(&context).await,
            context,
            store,
            dir,
            next: 1,
        }
    }

    fn picture(&mut self, name: &str, width: u32, height: u32) -> PendingAttachment {
        let number = self.next;
        self.next += 1;
        self.store
            .ingest_bytes(self.session, number, name, png(width, height))
            .unwrap()
    }

    fn service(&self, provider: &Arc<Scripted>) -> AgentService {
        AgentService::new(provider.clone(), self.context.clone())
            .with_tool_registry(Arc::new(tools()))
            .with_working_directory(self.dir.path().to_path_buf())
    }

    async fn ask(
        &self,
        service: &AgentService,
        text: &str,
        attachments: Vec<PendingAttachment>,
    ) -> Result<AgentResponse, AgentError> {
        let options = RequestOptions {
            attachments,
            ..Default::default()
        };
        service
            .send_with_options(self.session, text.to_string(), None, options)
            .await
    }

    async fn stored(&self) -> usize {
        MessageService::new(self.context.clone())
            .list_messages_for_session(self.session)
            .await
            .unwrap()
            .len()
    }
}

fn vision_model(script: Vec<Say>) -> Arc<Scripted> {
    Arc::new(Scripted::new(script).reading_images(YES))
}

/// A user message as short strings: its texts, and `<image>`.
fn shape(message: &Message) -> Vec<String> {
    let block = |b: &ContentBlock| match b {
        ContentBlock::Text { text } => text.clone(),
        ContentBlock::Image {
            source: ImageSource::Base64 { data, .. },
        } => {
            assert!(!data.is_empty());
            "<image>".to_string()
        }
        other => format!("{other:?}"),
    };
    message.content.iter().map(block).collect()
}

fn last_user(request: &LLMRequest) -> Vec<String> {
    let user = |m: &&Message| m.role == Role::User;
    shape(request.messages.iter().rev().find(user).unwrap())
}

fn refusal(result: Result<AgentResponse, AgentError>) -> Refused {
    match result {
        Err(AgentError::Images(refusal)) => refusal.reason,
        other => panic!("expected a refusal, got {:?}", other.map(|r| r.content)),
    }
}

/// AT-06, AT-17, AT-18: images go with their labels before the text, and are
/// still there for the next message and for another process.
#[tokio::test]
async fn images_reach_the_model_and_stay_in_the_conversation() {
    let mut f = Fixture::new().await;
    let provider = vision_model(vec![]);
    let service = f.service(&provider);
    let (a, b) = (f.picture("before.png", 4, 3), f.picture("after.png", 5, 6));
    f.ask(&service, "what changed?", vec![a, b]).await.unwrap();
    let first = [
        "Image #1: before.png (4×3)",
        "<image>",
        "Image #2: after.png (5×6)",
        "<image>",
        "what changed?",
    ];
    assert_eq!(last_user(&provider.requests()[0]), first);

    f.ask(&service, "and now?", vec![]).await.unwrap();
    // After a restart everything is rebuilt from the database.
    let restarted = f.service(&provider);
    f.ask(&restarted, "still?", vec![]).await.unwrap();
    for request in &provider.requests()[1..] {
        assert_eq!(shape(&request.messages[0]), first);
    }
}

/// AT-07: an image alone is a message.
#[tokio::test]
async fn an_image_without_text_can_be_sent() {
    let mut f = Fixture::new().await;
    let provider = vision_model(vec![]);
    let service = f.service(&provider);
    let picture = f.picture("a.png", 4, 3);
    f.ask(&service, "", vec![picture]).await.unwrap();
    f.ask(&service, "next", vec![]).await.unwrap();
    for request in provider.requests() {
        assert_eq!(
            shape(&request.messages[0]),
            ["Image #1: a.png (4×3)", "<image>"]
        );
    }
}

/// AT-10: nothing is sent or stored, and the image's file stays.
#[tokio::test]
async fn a_model_that_reads_no_images_refuses_the_message() {
    let mut f = Fixture::new().await;
    let provider = Arc::new(Scripted::new(vec![]).reading_images(NO));
    let service = f.service(&provider);
    let picture = f.picture("a.png", 4, 3);
    let result = f.ask(&service, "look", vec![picture.clone()]).await;
    assert_eq!(refusal(result), Refused::NoVision);
    assert!(provider.requests().is_empty());
    assert_eq!(f.stored().await, 0);
    assert!(f.store.file_of(f.session, &picture.reference).is_some());
}

/// AT-11, AT-37: an answer covers one session, provider, address, model and
/// loaded model. Any other asks again, and going back does not.
#[tokio::test]
async fn an_answer_covers_exactly_what_was_asked() {
    let mut f = Fixture::new().await;
    let picture = f.picture("a.png", 4, 3);
    let mut provider = Scripted::new(vec![]);
    let service = f.service(&Arc::new(Scripted::new(vec![])));

    let ask = |provider: &Scripted, session| service.vision_key_for_test(provider, session);
    let first = ask(&provider, f.session);
    service.answer_vision(first.0.clone(), true);
    assert_eq!(ask(&provider, f.session).1, Some(true));
    assert_eq!(ask(&provider, Uuid::new_v4()).1, None, "session");

    provider.model = "other";
    assert_eq!(ask(&provider, f.session).1, None, "model");
    provider.model = "scripted-model";
    provider.name = "elsewhere";
    assert_eq!(ask(&provider, f.session).1, None, "provider");
    provider.name = "scripted";
    provider.endpoint = "http://localhost:2";
    assert_eq!(ask(&provider, f.session).1, None, "endpoint");
    provider.endpoint = "http://localhost:1";
    *provider.fingerprint.lock().unwrap() = Some(Fingerprint {
        model_file: Some("swapped.gguf".to_string()),
        ..Default::default()
    });
    assert_eq!(ask(&provider, f.session).1, None, "fingerprint");
    *provider.fingerprint.lock().unwrap() = None;
    assert_eq!(ask(&provider, f.session), (first.0, Some(true)), "back");

    // Through a request: asked, answered no, then yes.
    let provider = Arc::new(Scripted::new(vec![]).named("p", "m"));
    let service = f.service(&provider);
    let result = f.ask(&service, "look", vec![picture.clone()]).await;
    assert_eq!(refusal(result), Refused::UnknownVision);
    let key = VisionKey::new(f.session, provider.as_ref(), "m");
    service.answer_vision(key.clone(), false);
    let result = f.ask(&service, "look", vec![picture.clone()]).await;
    assert_eq!(refusal(result), Refused::NoVision);
    assert!(provider.requests().is_empty());
    service.answer_vision(key, true);
    f.ask(&service, "look", vec![picture]).await.unwrap();
    assert_eq!(provider.requests().len(), 1);
}

/// AT-34: a remote provider is refused without contacting it, and without
/// asking what its model reads.
#[tokio::test]
async fn a_remote_provider_needs_permission() {
    let mut f = Fixture::new().await;
    let picture = f.picture("a.png", 4, 3);
    let provider = Arc::new(Scripted::new(vec![]).remote());
    let result = f
        .ask(&f.service(&provider), "look", vec![picture.clone()])
        .await;
    assert_eq!(refusal(result), Refused::Private(REMOTE));
    assert_eq!(provider.described.load(Ordering::SeqCst), 0);
    assert!(provider.requests().is_empty());

    let provider = Arc::new(Scripted::new(vec![]).remote().reading_images(YES));
    let service = f.service(&provider).with_images_allowed(true);
    f.ask(&service, "look", vec![picture]).await.unwrap();
    assert!(last_user(&provider.requests()[0]).contains(&"<image>".to_string()));
}

/// Earlier images become notes for a model that may not have them, and the
/// conversation goes on.
#[tokio::test]
async fn earlier_images_become_notes_after_a_switch() {
    let mut f = Fixture::new().await;
    let picture = f.picture("a.png", 4, 3);
    let mut service = f.service(&vision_model(vec![]));
    f.ask(&service, "look", vec![picture]).await.unwrap();
    assert_eq!(service.earlier_images(f.session).await.unwrap(), (1, 0));

    let remote = Arc::new(Scripted::new(vec![]).remote().reading_images(YES));
    service.set_provider(remote.clone());
    assert_eq!(service.earlier_images(f.session).await.unwrap(), (0, 1));
    f.ask(&service, "go on", vec![]).await.unwrap();
    assert_eq!(
        shape(&remote.requests()[0].messages[0]),
        [
            "[Image #1 \"a.png\", 4×3: not included in this request. You cannot see it. Ask \
             the user to attach it again if you need it.]",
            "look"
        ]
    );
}

/// AT-19: a stored file that is gone is a note, and the request succeeds.
#[tokio::test]
async fn a_missing_file_does_not_fail_the_request() {
    let mut f = Fixture::new().await;
    let picture = f.picture("a.png", 4, 3);
    let provider = vision_model(vec![]);
    let service = f.service(&provider);
    f.ask(&service, "look", vec![picture.clone()])
        .await
        .unwrap();
    f.store.discard(&picture);
    f.ask(&service, "again", vec![]).await.unwrap();
    let first = shape(&provider.requests()[1].messages[0]);
    assert!(first[0].contains("not included"), "{first:?}");
}

fn with_fallback(service: AgentService, provider: &Arc<Scripted>) -> AgentService {
    service.with_fallback(Fallback {
        provider: provider.clone(),
        on_error: true,
        on_overflow: true,
    })
}

/// AT-15: without permission the fallback gets nothing, local or remote.
#[tokio::test]
async fn an_image_never_moves_to_the_fallback_without_permission() {
    for local in [true, false] {
        let mut f = Fixture::new().await;
        let picture = f.picture("a.png", 4, 3);
        let main = vision_model(vec![Say::Status(500), Say::Text("fine"), Say::Status(500)]);
        let mut other = Scripted::new(vec![])
            .named("backup", "b")
            .reading_images(YES);
        other.local = local;
        let other = Arc::new(other);
        let service = with_fallback(f.service(&main), &other);

        let error = f
            .ask(&service, "look", vec![picture])
            .await
            .unwrap_err()
            .to_string();
        assert!(error.contains("API error (500)"), "{error}");
        assert!(
            error.contains(
                "The fallback provider backup was not used because the message has an image. \
                 [privacy] allow_images = true would permit it."
            ),
            "{error}"
        );
        assert!(other.requests().is_empty());
        assert_eq!(other.described.load(Ordering::SeqCst), 0);

        // A message without images may move, with a note for the earlier one.
        f.ask(&service, "ok", vec![]).await.unwrap();
        f.ask(&service, "go on", vec![]).await.unwrap();
        let requests = other.requests();
        assert_eq!(requests.len(), 1);
        assert!(shape(&requests[0].messages[0])[0].contains("not included"));
    }
}

/// With permission, only to a fallback whose model is known to read images.
#[tokio::test]
async fn a_permitted_fallback_must_read_images() {
    for (vision, moves) in [(YES, true), (NO, false), (Cap::Unknown, false)] {
        let mut f = Fixture::new().await;
        let picture = f.picture("a.png", 4, 3);
        let main = vision_model(vec![Say::Status(500)]);
        let other = Arc::new(
            Scripted::new(vec![])
                .named("backup", "b")
                .remote()
                .reading_images(vision),
        );
        let service = with_fallback(f.service(&main), &other).with_images_allowed(true);
        let result = f.ask(&service, "look", vec![picture]).await;
        assert_eq!(result.is_ok(), moves, "{vision:?}");
        match result {
            Ok(_) => assert!(last_user(&other.requests()[0]).contains(&"<image>".to_string())),
            Err(error) => {
                assert!(other.requests().is_empty());
                let error = error.to_string();
                assert!(error.contains("was not used"), "{error}");
                assert!(!error.contains("allow_images"), "{error}");
            }
        }
    }
}

/// AT-35: the permission alone sends nothing anywhere else.
#[tokio::test]
async fn without_a_fallback_a_failure_is_the_end() {
    let mut f = Fixture::new().await;
    let picture = f.picture("a.png", 4, 3);
    let main = vision_model(vec![Say::Status(500)]);
    let service = f.service(&main).with_images_allowed(true);
    let error = f
        .ask(&service, "look", vec![picture])
        .await
        .unwrap_err()
        .to_string();
    assert_eq!(main.requests().len(), 1);
    assert!(!error.contains("fallback"), "{error}");
    // A local server without its vision file is a frequent cause.
    assert!(error.contains("held 1 image."), "{error}");
    assert!(error.contains("mmproj"), "{error}");
}

/// AT-13: the check is about the model the router chose, and a default model
/// that reads images takes over from one that does not.
#[tokio::test]
async fn the_router_gives_way_to_a_model_that_reads_images() {
    use crate::llm::provider::router::ModelRouter;
    use crate::llm::provider::{LLMResponse, ProviderStream};

    /// Reads images with its default model only.
    struct Two(Scripted);

    #[async_trait::async_trait]
    impl Provider for Two {
        async fn complete(&self, r: LLMRequest) -> crate::llm::provider::Result<LLMResponse> {
            self.0.complete(r).await
        }
        async fn stream(&self, r: LLMRequest) -> crate::llm::provider::Result<ProviderStream> {
            self.0.stream(r).await
        }
        fn vision(&self, model: &str) -> Cap {
            Cap::Detected(model == "default-model")
        }
        fn is_local(&self) -> bool {
            true
        }
        fn name(&self) -> &str {
            "two"
        }
        fn default_model(&self) -> &str {
            self.0.model
        }
        fn supported_models(&self) -> Vec<String> {
            Vec::new()
        }
        fn context_window(&self, _: &str) -> Option<u32> {
            Some(128_000)
        }
        fn calculate_cost(&self, _: &str, _: u32, _: u32) -> f64 {
            0.0
        }
    }

    let mut f = Fixture::new().await;
    let picture = f.picture("a.png", 4, 3);
    let router = ModelRouter::new("two", "text-only", "two", "text-only", "two", "text-only");
    for (default, answers) in [("default-model", true), ("text-default", false)] {
        let provider = Arc::new(Two(Scripted::new(vec![]).named("two", default)));
        let service = AgentService::new(provider.clone(), f.context.clone())
            .with_model_router(router.clone());
        let result = f.ask(&service, "look", vec![picture.clone()]).await;
        if answers {
            result.unwrap();
            assert_eq!(provider.0.requests()[0].model, "default-model");
            // Clear the row, so that the picture can be sent again.
            MessageService::new(f.context.clone())
                .delete_messages_for_session(f.session)
                .await
                .unwrap();
        } else {
            match result {
                Err(AgentError::Images(refusal)) => assert_eq!(refusal.key.model, "text-only"),
                other => panic!("{:?}", other.map(|r| r.content)),
            }
        }
    }
}

/// AT-20: tool output goes first, then the oldest earlier images, and the
/// image being asked about stays.
#[tokio::test]
async fn a_small_window_drops_earlier_images_and_keeps_the_current_one() {
    let mut f = Fixture::new().await;
    std::fs::write(f.dir.path().join("big.txt"), "word ".repeat(3_000)).unwrap();
    let provider = Arc::new(
        Scripted::new(vec![
            Say::Text("one"),
            read("big.txt"),
            read("big.txt"),
            read("big.txt"),
            Say::Text("two"),
        ])
        .reading_images(YES)
        .windowed(13_000),
    );
    let service = f.service(&provider);
    let (a, b) = (
        f.picture("a.png", 1400, 1400),
        f.picture("b.png", 1400, 1400),
    );
    f.ask(&service, "first", vec![a]).await.unwrap();
    f.ask(&service, "second", vec![b]).await.unwrap();

    let requests = provider.requests();
    let images = |i: usize| {
        let text = requests[i].messages.iter().flat_map(shape_of_any);
        text.filter(|t| t == "<image>").count()
    };
    assert_eq!(images(1), 2, "both fit at first");
    let last = requests.len() - 1;
    let elided = serde_json::to_string(&requests[last].messages).unwrap();
    assert!(elided.contains("[output elided]"));
    assert_eq!(images(last), 1);
    assert!(elided.contains("Image #2: b.png"), "the current one stays");
    assert!(elided.contains("[Image #1"), "the earlier one is a note");
}

fn shape_of_any(message: &Message) -> Vec<String> {
    let image = |b: &ContentBlock| match b {
        ContentBlock::Image { .. } => "<image>".to_string(),
        _ => String::new(),
    };
    message.content.iter().map(image).collect()
}

/// AT-20, last part: an image that cannot fit is refused before anything is
/// sent or stored, with the figures.
#[tokio::test]
async fn an_image_larger_than_the_window_is_refused() {
    let mut f = Fixture::new().await;
    let provider = Arc::new(Scripted::new(vec![]).reading_images(YES).windowed(8_192));
    let picture = f.picture("a.png", 2800, 2800);
    let result = f.ask(&f.service(&provider), "look", vec![picture]).await;
    assert_eq!(
        refusal(result),
        Refused::WindowTooSmall {
            tokens: 10_000,
            window: 8_192
        }
    );
    assert!(provider.requests().is_empty());
    assert_eq!(f.stored().await, 0);
}

/// AT-22: the provider's count for a request with images teaches nothing
/// about text.
#[tokio::test]
async fn a_request_with_images_does_not_calibrate() {
    let mut f = Fixture::new().await;
    let provider = vision_model(vec![]);
    let service = AgentService::new(provider.clone(), f.context.clone());
    // 100 prompt tokens are reported, far more than estimated.
    let picture = f.picture("a.png", 4, 3);
    let first = f.ask(&service, "a", vec![picture]).await.unwrap();
    assert_eq!(first.context.unwrap().image_tokens, 1);
    f.ask(&service, "a", vec![]).await.unwrap();
    assert_eq!(service.calibration_for_test(), 1.0, "an earlier one counts");

    MessageService::new(f.context.clone())
        .delete_messages_for_session(f.session)
        .await
        .unwrap();
    f.ask(&service, "a", vec![]).await.unwrap();
    assert!(service.calibration_for_test() > 1.0, "text does");
}

/// AT-32: the context holds references, and the bytes are read for the call.
#[tokio::test]
async fn tool_rounds_carry_no_image_bytes_in_the_context() {
    let mut f = Fixture::new().await;
    std::fs::write(f.dir.path().join("a.txt"), "x").unwrap();
    let mut script = vec![];
    for _ in 0..5 {
        script.extend([
            read("a.txt"),
            Say::Calls(vec![("ls", serde_json::json!({}))]),
        ]);
    }
    let provider = vision_model(script);
    let picture = f.picture("a.png", 300, 300);
    f.ask(&f.service(&provider), "look", vec![picture.clone()])
        .await
        .unwrap();
    for request in provider.requests() {
        let images = request.messages.iter().flat_map(shape_of_any);
        assert_eq!(images.filter(|t| t == "<image>").count(), 1);
    }

    let block = ContentBlock::Image {
        source: ImageSource::Attachment(picture.reference),
    };
    assert!(serde_json::to_string(&block).unwrap().len() < 400);
}

/// NFR-01: nothing about images shows in a request without any.
#[tokio::test]
async fn a_conversation_without_images_asks_the_server_nothing() {
    let f = Fixture::new().await;
    let provider = Arc::new(Scripted::new(vec![]));
    let service = f.service(&provider);
    f.ask(&service, "hello", vec![]).await.unwrap();
    f.ask(&service, "again", vec![]).await.unwrap();
    assert_eq!(provider.described.load(Ordering::SeqCst), 0);
    let request = &provider.requests()[1];
    assert_eq!(shape(&request.messages[0]), ["hello"]);
    assert_eq!(last_user(request), ["again"]);
}

/// AT-31: a whole run at trace level leaves neither the image nor where it
/// came from in the logs, the errors or the database.
#[tokio::test]
async fn logs_and_database_hold_no_image_data() {
    #[derive(Clone, Default)]
    struct Log(Arc<Mutex<Vec<u8>>>);
    impl std::io::Write for Log {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    // With a single subscriber alive, a log line first reached by another
    // test's thread is switched off for good, for this one too.
    let _second = tracing::Dispatch::new(tracing_subscriber::registry());
    let _guard = tracing::subscriber::set_default(subscriber);

    let mut f = Fixture::new().await;
    let source = f.dir.path().join("private-place");
    std::fs::create_dir(&source).unwrap();
    std::fs::write(source.join("a.png"), png(40, 30)).unwrap();
    let picture = f.store.ingest(f.session, 1, &source.join("a.png")).unwrap();
    f.next = 2;
    let bytes = f.store.read(f.session, &picture.reference).unwrap();
    let data = base64::engine::general_purpose::STANDARD.encode(bytes);

    let provider = vision_model(vec![Say::Text("seen"), Say::Status(400)]);
    // The project directory is logged by itself: not the image's.
    let service = f
        .service(&provider)
        .with_working_directory(std::env::temp_dir());
    f.ask(&service, "look", vec![picture]).await.unwrap();
    let error = f.ask(&service, "again", vec![]).await.unwrap_err();
    assert!(serde_json::to_string(&provider.requests()[0].messages)
        .unwrap()
        .contains(&data));

    let rows = MessageService::new(f.context.clone())
        .list_messages_for_session(f.session)
        .await
        .unwrap();
    let paths: Vec<(Option<String>, Option<String>)> =
        sqlx::query_as("SELECT path, original_name FROM attachments")
            .fetch_all(&f.context.pool())
            .await
            .unwrap();
    let log = String::from_utf8_lossy(&log.0.lock().unwrap()).into_owned();
    assert!(log.contains("Sending"), "the log was captured");
    let request = format!("{:?}", provider.requests()[0]);
    for text in [
        log,
        error.to_string(),
        format!("{error:?}"),
        format!("{rows:?}{paths:?}"),
        request,
    ] {
        assert!(!text.contains(&data[..40]), "image data");
        assert!(!text.contains("private-place"), "source path");
    }
}
