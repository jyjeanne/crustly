//! AT-48 to AT-50 of docs/tui-redesign.md.

use super::*;
use crate::config::credentials::tests::{capture_logs, FakeLookup};
use crate::llm::agent::test_support::{self, Scripted};
use crate::llm::agent::AgentService;
use crate::tui::events::TuiEvent;
use crate::tui::render::tests::render_to_string;
use crossterm::event::KeyModifiers;

async fn app(config: Config) -> (App, Arc<Scripted>, tempfile::TempDir) {
    let model = Arc::new(Scripted::new(Vec::new()));
    let context = test_support::context().await;
    let agent = AgentService::new(model.clone(), context.clone());
    let mut app = App::new(Arc::new(agent), context);
    app.set_config(Arc::new(config));
    let dir = tempfile::tempdir().unwrap();
    app.set_user_config(Some(dir.path().join("config.toml")));
    app.mode = AppMode::Settings;
    (app, model, dir)
}

async fn press(app: &mut App, code: KeyCode) {
    let key = KeyEvent::new(code, KeyModifiers::NONE);
    app.handle_event(TuiEvent::Key(key)).await.unwrap();
}

fn select(app: &mut App, key: &str) {
    let place = SETTINGS.iter().position(|setting| setting.key == key);
    app.settings.selected = place.unwrap();
}

fn saved(dir: &tempfile::TempDir) -> String {
    std::fs::read_to_string(dir.path().join("config.toml")).unwrap_or_default()
}

#[tokio::test]
async fn at_50_a_change_is_saved_and_the_interface_follows() {
    let (mut app, _, dir) = app(Config::default()).await;
    std::fs::write(
        dir.path().join("config.toml"),
        "# mine\n[ui]\nascii = false # for now\n",
    )
    .unwrap();
    select(&mut app, "ascii");
    press(&mut app, KeyCode::Right).await;
    assert_eq!(saved(&dir), "# mine\n[ui]\nascii = true # for now\n");
    assert!(app.theme.ascii && app.ui().ascii);
    press(&mut app, KeyCode::Char('r')).await;
    assert_eq!(saved(&dir), "# mine\n[ui]\nascii = false # for now\n");
    assert!(!app.theme.ascii);

    select(&mut app, "theme");
    press(&mut app, KeyCode::Right).await;
    assert_eq!(app.ui().theme, UiTheme::Light);
    press(&mut app, KeyCode::Left).await;
    press(&mut app, KeyCode::Left).await;
    assert_eq!(app.ui().theme, UiTheme::Terminal);
}

#[tokio::test]
async fn what_needs_a_restart_says_so_and_leaves_the_run_alone() {
    let (mut app, _, dir) = app(Config::default()).await;
    select(&mut app, "profile");
    press(&mut app, KeyCode::Right).await;
    assert_eq!(saved(&dir), "[tools]\nprofile = \"core\"\n");
    assert_eq!(app.config.tools.profile, ToolProfile::Auto);
    let screen = render_to_string(&app, 80, 24);
    assert!(screen.contains("← core →  next start"), "{screen}");
    // Closed and opened again, it still shows what will apply.
    press(&mut app, KeyCode::Esc).await;
    app.switch_mode(AppMode::Settings).await.unwrap();
    assert!(render_to_string(&app, 80, 24).contains("← core →"));
}

#[tokio::test]
async fn full_auto_at_start_is_confirmed() {
    let (mut app, _, dir) = app(Config::default()).await;
    select(&mut app, "mode");
    press(&mut app, KeyCode::Left).await;
    assert_eq!(saved(&dir), "");
    press(&mut app, KeyCode::Enter).await;
    press(&mut app, KeyCode::Char('n')).await;
    assert_eq!(saved(&dir), "");
    press(&mut app, KeyCode::Left).await;
    press(&mut app, KeyCode::Char('y')).await;
    assert_eq!(saved(&dir), "[plan_mode]\nmode = \"full_auto\"\n");
    assert_eq!(app.auto_mode(), PlanExecMode::Interactive, "not this run");
    assert_eq!(app.mode, AppMode::Settings);
}

#[tokio::test]
async fn a_value_set_elsewhere_is_locked() {
    let mut config = Config::default();
    let file = PathBuf::from("/work/.crustly/config.toml");
    config
        .origin
        .project
        .insert("memory.long_term".into(), file);
    let (mut app, _, dir) = app(config).await;
    select(&mut app, "long_term");
    press(&mut app, KeyCode::Right).await;
    assert_eq!(saved(&dir), "");
    let screen = render_to_string(&app, 80, 24);
    assert!(
        screen.contains("set by /work/.crustly/config.toml"),
        "{screen}"
    );

    let mut config = Config::default();
    config.origin.only = Some("/tmp/other.toml".into());
    app.set_config(Arc::new(config));
    select(&mut app, "mouse");
    press(&mut app, KeyCode::Right).await;
    assert_eq!(saved(&dir), "");
    assert!(!app.ui().mouse);
}

#[tokio::test]
async fn an_invalid_file_is_not_touched() {
    let (mut app, _, dir) = app(Config::default()).await;
    std::fs::write(dir.path().join("config.toml"), "[ui\n").unwrap();
    select(&mut app, "mouse");
    press(&mut app, KeyCode::Right).await;
    assert_eq!(saved(&dir), "[ui\n");
    assert!(!app.ui().mouse);
    let screen = render_to_string(&app, 100, 30);
    assert!(screen.contains("! Not saved."), "{screen}");
}

/// AT-48 and AT-49: the source of each key, never the key, without looking
/// anything up again.
#[tokio::test]
async fn at_48_the_state_of_the_keys_is_shown_and_never_a_key() {
    let secret = |of: &str| format!("value-of-{of}-{}", 4 * 1024);
    let lookup = FakeLookup::default()
        .with_env("ANTHROPIC_API_KEY", &secret("env"))
        .with_keyring("anthropic_api_key", &secret("ring"))
        .with_keyring("strata_api_key", &secret("strata"));
    let text = format!(
        "[providers.gemini]\nenabled = true\napi_key = \"{}\"\n\
         [providers.openai_compatible.strata]\nendpoint = \"http://127.0.0.1:1/v1\"\n\
         [providers.openai_compatible.lab]\nendpoint = \"http://127.0.0.1:2/v1\"\n",
        secret("file")
    );
    let mut config: Config = toml::from_str(&text).unwrap();
    Config::resolve_provider_api_keys(&mut config, &lookup);
    let (mut app, model, _dir) = app(config).await;

    let mut seen = String::new();
    let logs = capture_logs(|| {
        for selected in 0..app.settings_rows() {
            app.settings.selected = selected;
            seen.push_str(&render_to_string(&app, 140, 42));
        }
    });
    for of in ["env", "ring", "strata", "file"] {
        assert!(!seen.contains(&secret(of)) && !logs.contains(&secret(of)));
    }
    let states: Vec<_> = app
        .key_rows()
        .into_iter()
        .map(|row| (row.provider, row.state))
        .collect();
    let expected = [
        ("anthropic", KeyState::Set),
        ("openai", KeyState::Absent),
        ("gemini", KeyState::Set),
        ("azure", KeyState::Absent),
        ("qwen", KeyState::Absent),
        ("lab", KeyState::NotNeeded),
        ("strata", KeyState::Set),
    ];
    let expected = expected.map(|(name, state)| (name.to_string(), state));
    assert_eq!(states[..], expected);
    let rows = app.key_rows();
    assert!(rows[0].advice.contains("the variable ANTHROPIC_API_KEY"));
    assert!(rows[2].advice.contains("[providers.gemini]"));
    assert!(rows[6].advice.contains("crustly keyring set strata"));
    assert!(model.requests().is_empty(), "AT-49");
}

#[tokio::test]
async fn a_refused_key_is_marked_until_it_works() {
    let (mut app, _, _dir) = app(Config::default()).await;
    let session = uuid::Uuid::new_v4();
    let refused = |app: &App| !app.settings.refused.is_empty();
    let network = Some(ErrorCategory::Connection);
    let error = TuiEvent::Error(session, "no answer".into(), network);
    app.handle_event(error).await.unwrap();
    assert!(!refused(&app));
    let refusal = Some(ErrorCategory::Authentication);
    let error = TuiEvent::Error(session, "401".into(), refusal);
    app.handle_event(error).await.unwrap();
    assert!(refused(&app));
    app.note_key_answer(None);
    assert!(!refused(&app));
}
