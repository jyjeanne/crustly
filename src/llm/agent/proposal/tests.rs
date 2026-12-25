use super::*;
use crate::llm::agent::test_support::{check, draft, step};

fn origin() -> Origin {
    Origin {
        session: Uuid::new_v4(),
        request: "please".to_string(),
        architect_session: Uuid::new_v4(),
        revision: 1,
        supersedes: None,
    }
}

fn root() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("src")).unwrap();
    std::fs::write(dir.path().join("src/a.rs"), "a").unwrap();
    std::fs::write(dir.path().join("secret.txt"), "s").unwrap();
    dir
}

use FileOperation::{Create, Delete, Modify};

/// AT-03, the validation part.
#[test]
fn every_error_is_reported_at_once() {
    let dir = root();
    let mut second = step("two", &[("src/missing.rs", Modify)]);
    second.depends_on = vec![3, 0];
    let errors = check(
        dir.path(),
        draft(vec![step("one", &[("../out.rs", Create)]), second]),
    )
    .unwrap_err();
    assert_eq!(errors.len(), 4, "{errors:#?}");
    assert!(errors[0].contains("../out.rs"));
    assert!(errors.iter().any(|e| e.contains("src/missing.rs")));
}

#[test]
fn instructions_may_be_as_long_as_the_limit() {
    let dir = root();
    let with = |chars: usize| {
        let mut long = step("one", &[("src/a.rs", Modify)]);
        long.instructions = "é".repeat(chars);
        check(dir.path(), draft(vec![long]))
    };
    assert!(with(MAX_INSTRUCTIONS_CHARS).is_ok());
    let errors = with(MAX_INSTRUCTIONS_CHARS + 1).unwrap_err();
    assert_eq!(
        errors,
        ["step 1: instructions: at most 8000 characters, got 8001"]
    );
}

/// A model cannot respect a limit it is not told.
#[test]
fn the_schema_states_the_limits() {
    use crate::llm::tools::Tool;
    let tool = crate::llm::tools::submit_proposal::SubmitProposalTool {
        submission: Default::default(),
        denied: std::sync::Arc::new(|_| None),
        read_before: Default::default(),
        uncommitted: Default::default(),
    };
    let schema = tool.input_schema();
    let says = |pointer: &str, limit: usize| {
        let text = schema.pointer(pointer).unwrap()["description"]
            .as_str()
            .unwrap();
        assert!(text.contains(&limit.to_string()), "{pointer}: {text}");
    };
    says("/properties/title", MAX_TITLE_CHARS);
    says("/properties/summary", MAX_SUMMARY_CHARS);
    says("/properties/steps", MAX_STEPS);
    let step = "/properties/steps/items/properties";
    says(&format!("{step}/title"), MAX_TITLE_CHARS);
    says(&format!("{step}/instructions"), MAX_INSTRUCTIONS_CHARS);
}

#[test]
fn unusable_paths_are_refused() {
    let dir = root();
    for path in [
        "/etc/passwd",
        ".git/hooks/pre-commit",
        "vendor/.GIT/config",
        ".crustly/config.toml",
        "secret.txt",
        "src",
        "src/",
        "",
        ".",
        "a\u{202e}b.rs",
        "a\u{1b}[31m.rs",
    ] {
        let result = check(dir.path(), draft(vec![step("s", &[(path, Create)])]));
        assert!(result.is_err(), "{path:?} was accepted");
    }
}

#[cfg(unix)]
#[test]
fn a_symlink_out_of_the_project_is_refused() {
    let dir = root();
    let outside = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(outside.path(), dir.path().join("link")).unwrap();
    std::fs::create_dir(dir.path().join(".git")).unwrap();
    std::os::unix::fs::symlink(dir.path().join(".git"), dir.path().join("hidden")).unwrap();
    for path in ["link/x.rs", "hidden/config"] {
        assert!(check(dir.path(), draft(vec![step("s", &[(path, Create)])])).is_err());
    }
}

#[test]
fn targets_follow_what_earlier_steps_do() {
    let dir = root();
    let ok = |steps| check(dir.path(), draft(steps)).is_ok();
    assert!(ok(vec![
        step("new", &[("src/b.rs", Create)]),
        step("again", &[("src/b.rs", Modify)]),
    ]));
    assert!(ok(vec![
        step("drop", &[("src/a.rs", Delete)]),
        step("new", &[("./src/a.rs", Create)]),
    ]));
    assert!(!ok(vec![step("new", &[("src/a.rs", Create)])]));
    assert!(!ok(vec![
        step("drop", &[("src/a.rs", Delete)]),
        step("edit", &[("src/a.rs", Modify)]),
    ]));
    assert!(!ok(vec![step(
        "twice",
        &[("src/a.rs", Modify), ("./src/a.rs", Delete)]
    )]));
    assert!(!ok(vec![step("none", &[])]));
    assert!(!ok(Vec::new()));
}

/// AT-04.
#[test]
fn a_draft_cannot_carry_an_approval() {
    let mut value = serde_json::to_value(draft(vec![step("s", &[("a", Create)])])).unwrap();
    assert!(serde_json::from_value::<ProposalDraft>(value.clone()).is_ok());
    value["approved"] = serde_json::json!(true);
    let error = serde_json::from_value::<ProposalDraft>(value).unwrap_err();
    assert!(error.to_string().contains("approved"), "{error}");
}

/// AT-20.
#[test]
fn escape_sequences_never_reach_the_proposal() {
    let dir = root();
    let mut input = draft(vec![step("s", &[("src/a.rs", Modify)])]);
    input.title = "Safe\u{1b}[2K\u{1b}[1Gtitle\nnext".to_string();
    input.summary = "a\u{1b}]0;owned\u{7}b\u{202e}c\u{200b}d\r\n\ttab\u{9b}".to_string();
    input.steps[0].instructions = "x\u{1b}]8;;http://evil\u{1b}\\link\u{e0041}".to_string();
    let proposal = check(dir.path(), input)
        .unwrap()
        .into_proposal(origin(), RoleUsage::default());
    let plan = proposal.plan();
    assert_eq!(plan.title, "Safetitle next");
    assert_eq!(plan.description, "abcd\n\ttab");
    assert_eq!(plan.tasks[0].description, "xlink");
    // An unfinished sequence hides no more than its own line.
    assert_eq!(clean_text("a\u{1b}]0;x\nb"), "a\nb");
}

#[test]
fn warnings_name_what_the_reviewer_should_know() {
    let dir = root();
    let mut one = step("s", &[("src/a.rs", Modify)]);
    one.acceptance_criteria.clear();
    let dirty = HashSet::from([resolve_in("src/a.rs", dir.path())]);
    let warnings = Validation {
        root: dir.path(),
        denied: &|_| None,
        read: &HashSet::new(),
        uncommitted: &dirty,
    }
    .check(draft(vec![one]))
    .unwrap();
    assert_eq!(warnings.warnings().len(), 3, "{:?}", warnings.warnings());
}

/// AT-06.
#[test]
fn an_approval_names_what_was_shown() {
    let dir = root();
    let proposal = check(dir.path(), draft(vec![step("s", &[("src/a.rs", Modify)])]))
        .unwrap()
        .into_proposal(origin(), RoleUsage::default());
    let hash = proposal.hash().to_string();
    assert_eq!(proposal.clone().approve("other").unwrap_err(), HashMismatch);
    let approved = proposal.clone().approve(&hash).unwrap();
    assert_eq!(approved.plan().status, PlanStatus::Approved);
    assert_eq!(approved.hash(), hash);

    // The file changes: stale, and approving anyway is another proposal.
    assert!(stale_files(proposal.plan(), dir.path()).is_empty());
    std::fs::write(dir.path().join("src/a.rs"), "changed").unwrap();
    assert_eq!(stale_files(proposal.plan(), dir.path()), ["src/a.rs"]);
    let rebased = proposal.rebased(dir.path());
    assert_ne!(rebased.hash(), hash);
    assert!(stale_files(rebased.plan(), dir.path()).is_empty());
    assert!(rebased.approve(&hash).is_err());
}

/// AT-28.
#[test]
fn every_field_the_editor_receives_is_part_of_the_approval() {
    let dir = root();
    let mut two = step("two", &[("src/b.rs", Create)]);
    two.depends_on = vec![1];
    let plan = check(
        dir.path(),
        draft(vec![step("one", &[("src/a.rs", Modify)]), two]),
    )
    .unwrap()
    .into_proposal(origin(), RoleUsage::default())
    .plan()
    .clone();
    let hash = content_hash(&plan);
    type Change = fn(&mut PlanDocument);
    let changes: &[(&str, Change)] = &[
        ("title", |p| p.title.push('x')),
        ("summary", |p| p.description.push('x')),
        ("request", |p| {
            p.architect.as_mut().unwrap().request.push('x')
        }),
        ("assumptions", |p| {
            p.architect.as_mut().unwrap().assumptions.push("x".into())
        }),
        ("out of scope", |p| {
            p.architect.as_mut().unwrap().out_of_scope.push("x".into())
        }),
        ("step title", |p| p.tasks[0].title.push('x')),
        ("instructions", |p| p.tasks[0].description.push('x')),
        ("path", |p| p.tasks[0].files[0].path.push('x')),
        ("operation", |p| p.tasks[0].files[0].operation = Delete),
        ("base hash", |p| p.tasks[0].files[0].base_sha256 = None),
        ("dependencies", |p| p.tasks[1].dependencies.clear()),
        ("criteria", |p| p.tasks[0].acceptance_criteria.clear()),
        ("steps", |p| {
            p.tasks.pop();
        }),
    ];
    for (field, change) in changes {
        let mut changed = plan.clone();
        change(&mut changed);
        assert_ne!(content_hash(&changed), hash, "{field}");
        assert!(
            ValidatedProposal::from_stored(changed.clone()).is_err(),
            "{field}"
        );
        assert!(
            ApprovedProposal::resume(changed, Some(&hash)).is_err(),
            "{field}"
        );
    }
    let mut same = plan.clone();
    same.status = PlanStatus::InProgress;
    same.tasks[0].notes = Some("n".into());
    assert_eq!(content_hash(&same), hash);
    assert!(ApprovedProposal::resume(same.clone(), Some(&hash)).is_ok());
    assert!(ApprovedProposal::resume(same, None).is_err());
}

#[test]
fn a_revision_starts_from_the_same_draft() {
    let dir = root();
    let mut two = step("two", &[("src/b.rs", Create)]);
    two.depends_on = vec![1];
    let input = draft(vec![step("one", &[("src/a.rs", Modify)]), two]);
    let proposal = check(dir.path(), input.clone())
        .unwrap()
        .into_proposal(origin(), RoleUsage::default());
    assert_eq!(ProposalDraft::of_plan(proposal.plan()), input);
}

#[test]
fn sensitive_files_are_recognised_at_any_depth() {
    for path in [
        "build.rs",
        "crates/x/build.rs",
        ".cargo/config.toml",
        ".github/workflows/ci.yml",
        "Makefile",
        "web/package.json",
        "scripts/run.sh",
        ".husky/pre-commit",
    ] {
        assert!(is_sensitive(path), "{path}");
    }
    for path in ["src/build.rs.md", "src/main.rs", "github/x.rs"] {
        assert!(!is_sensitive(path), "{path}");
    }
}
