use std::path::PathBuf;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::{
    app::{Action, App, Effect, Overlay, RequestKind, View},
    config,
    domain::{Commit, HistoryPage, ObjectFormat, Oid, Repository, Signature, Status},
    git::{GitClient, GitError},
    runtime::{Coordinator, GitQuery, GitResult, RequestKey, Response},
};

use super::{driver::apply_paste, effects::*, input::*, render};

fn app() -> App {
    App::new(
        Repository {
            root: PathBuf::from("/tmp/repo"),
            worktree: Some(PathBuf::from("/tmp/repo")),
            git_dir: PathBuf::from("/tmp/repo/.git"),
            bare: false,
            object_format: ObjectFormat::Sha1,
            git_version: "2.45.1".into(),
            head: None,
            branch: Some("main".into()),
        },
        "HEAD".into(),
        Vec::new(),
        false,
    )
}

#[test]
fn same_view_reload_discards_a_deferred_preview() {
    for reload in [
        Effect::LoadRefs,
        Effect::LoadStashes,
        Effect::LoadBlame {
            revision: "HEAD".into(),
            path: crate::domain::GitPath::new(b"file".to_vec()),
        },
    ] {
        let mut schedule = super::driver::PreviewSchedule::default();
        schedule.queue(
            Effect::LoadPreview {
                revision: "old".into(),
                parent_index: 0,
            },
            std::time::Instant::now(),
        );
        assert_eq!(
            schedule.cancel_for_reload(&reload),
            Some(RequestKey::Preview)
        );
        assert_eq!(schedule.take(), None);
    }
}

#[test]
fn preview_schedule_starts_one_step_immediately_and_coalesces_repeats() {
    use std::time::{Duration, Instant};
    let mut schedule = super::driver::PreviewSchedule::default();
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let preview = |id: &str| Effect::LoadPreview {
        revision: id.into(),
        parent_index: 0,
    };
    schedule.queue(preview("one"), start);
    assert!(schedule.due(start));
    assert_eq!(schedule.take(), Some(preview("one")));
    schedule.queue(preview("two"), at(20));
    schedule.queue(preview("three"), at(30));
    assert!(!schedule.due(at(60)));
    // Holding down against the edge must not postpone the same preview.
    schedule.queue(preview("three"), at(65));
    assert!(schedule.due(at(70)));
    assert_eq!(schedule.take(), Some(preview("three")));
    assert!(!schedule.due(at(100)));
}

#[test]
fn repeat_and_wheel_follow_live_picker_state_without_an_intermediate_paint() {
    use crossterm::event::{Event, KeyEventKind, MouseEvent, MouseEventKind};
    use render::{Input, RenderConfig, RenderContext, Renderer};
    let mut app = app();
    let mut renderer = Renderer::new(RenderContext::new(RenderConfig::default()));
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
    terminal.draw(|frame| renderer.draw(frame, &app)).unwrap();
    let key = |kind| {
        Event::Key(KeyEvent::new_with_kind(
            KeyCode::Down,
            KeyModifiers::NONE,
            kind,
        ))
    };
    let wheel = Event::Mouse(MouseEvent {
        kind: MouseEventKind::ScrollDown,
        column: 10,
        row: 5,
        modifiers: KeyModifiers::NONE,
    });
    assert_eq!(
        renderer.input(key(KeyEventKind::Repeat), &app),
        Some(Input::Action(Action::Move(1)))
    );
    assert_eq!(renderer.input(key(KeyEventKind::Release), &app), None);
    app.update(Action::StartPalette, 10);
    assert_eq!(
        renderer.input(key(KeyEventKind::Repeat), &app),
        Some(Input::Action(Action::PaletteMove(1)))
    );
    assert_eq!(
        renderer.input(wheel.clone(), &app),
        Some(Input::Action(Action::PaletteMove(3)))
    );
    app.update(Action::CancelOverlay, 10);
    app.update(Action::StartSearch, 10);
    assert_eq!(renderer.input(wheel, &app), None);
}

#[test]
fn wheel_scrolls_the_hovered_patch_and_preserves_keyboard_focus() {
    use crate::app::Focus;
    use crossterm::event::{Event, MouseEvent, MouseEventKind};
    use render::{Input, RenderConfig, RenderContext, Renderer};
    let mut app = app();
    app.view = View::Status;
    app.apply_working_diff(crate::app::patch::fixture());
    let mut renderer = Renderer::new(RenderContext::new(RenderConfig::default()));
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 18)).unwrap();
    terminal.draw(|frame| renderer.draw(frame, &app)).unwrap();
    let wheel = |row| {
        Event::Mouse(MouseEvent {
            kind: MouseEventKind::ScrollDown,
            column: 10,
            row,
            modifiers: KeyModifiers::NONE,
        })
    };
    let Some(Input::Wheel {
        target,
        delta,
        rows,
    }) = renderer.input(wheel(14), &app)
    else {
        panic!("wheel missed stacked preview");
    };
    assert_eq!(target, Focus::Preview);
    assert_eq!(rows, 7);
    assert!(super::driver::apply_wheel(&mut app, target, delta, rows).is_empty());
    assert!(app.diff_scroll > 0);
    assert_eq!(app.focus, Focus::List);
    app.view = View::Log;
    app.commits.push(commit());
    app.focus = Focus::Preview;
    assert!(matches!(
        renderer.input(wheel(2), &app),
        Some(Input::Wheel {
            target: Focus::List,
            ..
        })
    ));
    assert_eq!(
        renderer.input(wheel(14), &app),
        None,
        "missing preview must not scroll the list"
    );
}

#[test]
fn diff_tree_escape_is_modal_even_with_errors_and_conflicting_remaps() {
    let mut app = app();
    app.view = View::StatusDiff;
    app.apply_working_diff(crate::app::patch::fixture());
    app.diff_scroll = 5;
    app.update(Action::ToggleDiffTree, 10);
    app.update(Action::Last, 10);
    app.apply_error(
        RequestKind::History,
        &GitError::Unsupported("history failed".into()),
    );
    let bindings = config::KeyBindings::from_config(&std::collections::BTreeMap::from([(
        "move-down".into(),
        "Esc".into(),
    )]))
    .unwrap();
    let action = resolve_action(
        &app,
        &bindings,
        KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
    )
    .unwrap();
    assert_eq!(action, Action::CancelOverlay);
    app.update(action, 10);
    assert_eq!(app.overlay, Overlay::None);
    assert_eq!(app.diff_scroll, 5);
    assert!(app.history_error.is_some());
}

#[cfg(unix)]
#[test]
fn a_full_worker_queue_coalesces_instead_of_failing_the_tui() {
    use std::{fs, os::unix::fs::PermissionsExt, time::Duration};

    let directory = tempfile::tempdir().unwrap();
    let helper = directory.path().join("fake-git");
    let marker = directory.path().join("started");
    fs::write(
        &helper,
        format!("#!/bin/sh\ntouch '{}'\nsleep 30\n", marker.display()),
    )
    .unwrap();
    fs::set_permissions(&helper, fs::Permissions::from_mode(0o755)).unwrap();
    let runner = crate::git::GitRunner::new(
        helper,
        crate::git::GitLimits {
            stdout_bytes: 1024,
            stderr_bytes: 1024,
            timeout: Duration::from_secs(10),
        },
    );
    let coordinator = Coordinator::new(GitClient::new(runner), 1, 1);
    let repository = app().repository;
    let query = || GitQuery::Refs {
        repository: repository.clone(),
    };
    coordinator.submit(RequestKey::Custom(1), query()).unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while !marker.exists() && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(marker.exists());
    let stale_generation = coordinator.submit(RequestKey::Preview, query()).unwrap();

    let mut pending = Pending::default();
    submit_or_defer(&coordinator, &mut pending, RequestKey::Preview, query()).unwrap();
    assert!(pending.contains_key(&RequestKey::Preview));
    assert!(
        !coordinator.is_current(RequestKey::Preview, stale_generation),
        "queue-full deferral left the prior generation current"
    );
    let mut state = app();
    apply_response(
        &mut state,
        &coordinator,
        Response {
            key: RequestKey::Preview,
            generation: stale_generation,
            result: Err(GitError::Timeout("stale preview")),
        },
        &mut pending,
    )
    .unwrap();
    assert!(state.preview_error.is_none(), "stale response was applied");

    coordinator.cancel(RequestKey::Custom(1));
    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    while pending.contains_key(&RequestKey::Preview) && std::time::Instant::now() < deadline {
        while coordinator.try_recv().is_some() {}
        retry_pending(&coordinator, &mut pending).unwrap();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        !pending.contains_key(&RequestKey::Preview),
        "newest deferred query was never accepted"
    );
    assert!(!coordinator.is_current(RequestKey::Preview, stale_generation));
}

#[test]
fn fuzzy_palette_keys_render_ranked_results_and_execute_with_custom_bindings() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("config.toml");
    std::fs::write(&path, "version = 1\n[keys]\ntoggle-preview = \"Ctrl+p\"\n").unwrap();
    let bindings = config::load(Some(&path), false).unwrap().bindings;
    let mut app = app();
    for character in ":tglpr".chars() {
        let key = KeyEvent::new(KeyCode::Char(character), KeyModifiers::NONE);
        let action = resolve_action(&app, &bindings, key).unwrap();
        app.update(action, 14);
    }
    let context =
        render::RenderContext::with_bindings(render::RenderConfig::default(), bindings.clone());
    let backend = ratatui::backend::TestBackend::new(60, 16);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| render::render_with_context(frame, &app, &context))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let rows: Vec<String> = (0..16)
        .map(|y| (0..60).map(|x| buffer[(x, y)].symbol()).collect())
        .collect();
    let row = rows
        .iter()
        .find(|row| row.contains("Toggle preview"))
        .unwrap();
    assert!(
        row.contains("Ctrl+p"),
        "palette must teach the effective shortcut: {row}"
    );
    assert!(rows.iter().any(|row| row.contains("2 results")));
    let action = resolve_action(
        &app,
        &bindings,
        KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
    )
    .unwrap();
    app.update(action, 14);
    assert!(!app.show_preview);
    assert_eq!(app.overlay, Overlay::None);
}

fn commit() -> Commit {
    let oid: Oid = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".parse().unwrap();
    Commit {
        id: oid,
        parents: Vec::new(),
        author: Signature {
            name: "Pat".into(),
            email: "pat@example.invalid".into(),
            timestamp: 0,
            timezone: "Z".into(),
        },
        committer: Signature {
            name: "Pat".into(),
            email: "pat@example.invalid".into(),
            timestamp: 0,
            timezone: "Z".into(),
        },
        decorations: Vec::new(),
        subject: "needle".into(),
        body: String::new(),
    }
}

#[test]
fn pasted_search_returns_every_generated_effect_for_dispatch() {
    let mut app = app();
    // Each prefix must move to a different commit. Staying on the same
    // pending selection deliberately reuses its existing request.
    let mut first = commit();
    first.id = "b".repeat(40).parse().unwrap();
    first.subject = "zebra".into();
    let mut second = commit();
    second.id = "c".repeat(40).parse().unwrap();
    second.subject = "zq".into();
    let _ = app.apply_history(HistoryPage {
        commits: vec![commit(), first, second],
        offset: 0,
        limit: 256,
        has_more: false,
    });
    let _ = app.update(Action::StartSearch, 10);
    let effects = apply_paste(&mut app, "zq", 10);
    assert_eq!(app.selected, 2);
    assert_eq!(
        effects.len(),
        2,
        "paste dropped an incremental preview effect"
    );
    assert!(
        effects
            .iter()
            .all(|effect| matches!(effect, Effect::LoadPreview { .. }))
    );
    let coordinator = Coordinator::new(GitClient::default(), 1, 8);
    let mut pending = Pending::default();
    dispatch_effects(&coordinator, &mut app, effects, &mut pending).unwrap();
    assert!(
        coordinator.is_current(RequestKey::Preview, 2),
        "both pasted-search effects were not dispatched/coalesced"
    );
}

#[test]
fn overlay_text_and_file_picker_paste_bypass_global_remaps() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("config.toml");
    std::fs::write(&path, "version = 1\n[keys]\nquit = \"x\"\n").unwrap();
    let bindings = config::load(Some(&path), false).unwrap().bindings;
    let key = KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE);

    let mut app = app();
    for overlay in [
        Overlay::Search {
            draft: String::new(),
            previous_query: String::new(),
            original_selected: 0,
            original_inspect_selected: 0,
            original_scroll: 0,
        },
        Overlay::Palette {
            draft: String::new(),
            selected: 0,
        },
        Overlay::FilePicker {
            draft: String::new(),
            selected: 0,
            original_scroll: 0,
        },
    ] {
        app.overlay = overlay;
        assert_eq!(
            resolve_action(&app, &bindings, key),
            Some(Action::SearchInput('x'))
        );
    }

    app.overlay = Overlay::FilePicker {
        draft: String::new(),
        selected: 0,
        original_scroll: 0,
    };
    let effects = apply_paste(&mut app, "xy", 10);
    assert!(effects.is_empty());
    assert!(matches!(
        &app.overlay,
        Overlay::FilePicker { draft, .. } if draft == "xy"
    ));
}

#[test]
fn help_overlay_honors_semantic_remaps_and_keeps_escape_modal() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("config.toml");
    std::fs::write(&path, "version = 1\n[keys]\nhelp = \"h\"\nquit = \"x\"\n").unwrap();
    let bindings = config::load(Some(&path), false).unwrap().bindings;
    let mut app = app();

    assert_eq!(
        resolve_action(
            &app,
            &bindings,
            KeyEvent::new(KeyCode::Char('h'), KeyModifiers::NONE)
        ),
        Some(Action::ToggleHelp)
    );
    assert_eq!(
        resolve_action(
            &app,
            &bindings,
            KeyEvent::new(KeyCode::Char('?'), KeyModifiers::NONE)
        ),
        None,
        "the old help key remained active after a remap"
    );

    let _ = app.update(Action::ToggleHelp, 10);
    assert_eq!(app.overlay, Overlay::Help);
    assert_eq!(
        resolve_action(
            &app,
            &bindings,
            KeyEvent::new(KeyCode::Char('h'), KeyModifiers::NONE)
        ),
        Some(Action::ToggleHelp)
    );
    assert_eq!(
        resolve_action(
            &app,
            &bindings,
            KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE)
        ),
        None,
        "the old quit key remained active inside help after a remap"
    );
    assert_eq!(
        resolve_action(
            &app,
            &bindings,
            KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)
        ),
        Some(Action::CancelOverlay)
    );
    let _ = app.update(Action::ToggleHelp, 10);
    assert_eq!(app.overlay, Overlay::None);
}

#[test]
fn modal_recovery_keys_override_conflicting_global_bindings() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("config.toml");
    std::fs::write(
        &path,
        "version = 1\n[keys]\nopen = \"r\"\nview-refs = \"esc\"\n",
    )
    .unwrap();
    let bindings = config::load(Some(&path), false).unwrap().bindings;
    let mut app = app();
    app.apply_error(RequestKind::History, &GitError::Timeout("history"));

    assert_eq!(
        resolve_action(
            &app,
            &bindings,
            KeyEvent::new(KeyCode::Char('r'), KeyModifiers::NONE)
        ),
        Some(Action::RetryFailed)
    );
    assert_eq!(
        resolve_action(
            &app,
            &bindings,
            KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)
        ),
        Some(Action::DismissErrors)
    );

    app.history_error = None;
    app.overlay = Overlay::Help;
    assert_eq!(
        resolve_action(
            &app,
            &bindings,
            KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)
        ),
        Some(Action::CancelOverlay)
    );
}

#[test]
fn invalidated_status_responses_cannot_mutate_a_new_tree_view() {
    for result in [
        Ok(GitResult::Status(Status {
            branch: Some("stale".into()),
            ..Status::default()
        })),
        Err(GitError::Timeout("status")),
    ] {
        let mut app = app();
        app.view = View::Status;
        let coordinator = Coordinator::new(GitClient::default(), 1, 8);
        let generation = coordinator
            .submit(
                RequestKey::Status,
                GitQuery::Status {
                    repository: app.repository.clone(),
                    include_ignored: false,
                },
            )
            .unwrap();
        let _ = app.update(Action::ViewTree, 10);
        let mut pending = Pending::default();
        invalidate_for_transition(&coordinator, &mut pending, View::Status, app.view);
        apply_response(
            &mut app,
            &coordinator,
            Response {
                key: RequestKey::Status,
                generation,
                result,
            },
            &mut pending,
        )
        .unwrap();
        assert_eq!(app.view, View::Tree);
        assert!(app.inspect.status.is_none());
        assert!(app.inspect_error.is_none());
        assert!(app.inspect.loading);
    }
}

#[test]
fn preview_responses_are_invalidated_across_distinct_view_contexts() {
    let mut app = app();
    let coordinator = Coordinator::new(GitClient::default(), 1, 8);
    let generation = coordinator
        .submit(
            RequestKey::Preview,
            GitQuery::CommitDetail {
                repository: app.repository.clone(),
                revision: "HEAD".into(),
                parent_index: 0,
                paths: Vec::new(),
            },
        )
        .unwrap();
    let previous = app.view;
    let _ = app.update(Action::ViewRefs, 10);
    let mut pending = Pending::default();
    invalidate_for_transition(&coordinator, &mut pending, previous, app.view);
    apply_response(
        &mut app,
        &coordinator,
        Response {
            key: RequestKey::Preview,
            generation,
            result: Err(GitError::Timeout("preview")),
        },
        &mut pending,
    )
    .unwrap();
    assert_eq!(app.view, View::Refs);
    assert!(app.preview_error.is_none());
    assert!(app.inspect_error.is_none());
}

#[test]
fn page_keys_use_each_layouts_real_history_height() {
    let mut app = app();
    let commits = (0_u64..40)
        .map(|index| Commit {
            id: format!("{index:040x}").parse().unwrap(),
            parents: Vec::new(),
            author: Signature {
                name: "Pat".into(),
                email: "pat@example.invalid".into(),
                timestamp: 0,
                timezone: "Z".into(),
            },
            committer: Signature {
                name: "Pat".into(),
                email: "pat@example.invalid".into(),
                timestamp: 0,
                timezone: "Z".into(),
            },
            decorations: Vec::new(),
            subject: format!("commit {index}"),
            body: String::new(),
        })
        .collect();
    let _ = app.apply_history(HistoryPage {
        commits,
        offset: 0,
        limit: 256,
        has_more: false,
    });
    for (width, expected) in [(60, 28), (100, 12), (140, 28)] {
        app.selected = 0;
        app.selected_oid = app.selected_commit().map(|commit| commit.id.clone());
        let rows = render::page_rows(&app, width, 30);
        let _ = app.update(Action::Page(1), rows);
        assert_eq!(app.selected, expected, "wrong page at width {width}");
    }
}

#[test]
fn keymap_uses_semantic_actions() {
    let mut app = app();
    assert_eq!(
        key_action(&app, KeyEvent::new(KeyCode::Char('j'), KeyModifiers::NONE)),
        Some(Action::Move(1))
    );
    assert!(handle_help_key(
        &mut app,
        &KeyEvent::new(KeyCode::Char('?'), KeyModifiers::NONE)
    ));
    assert_eq!(app.overlay, Overlay::Help);
    app.overlay = Overlay::None;
    assert_eq!(
        key_action(&app, KeyEvent::new(KeyCode::Char(':'), KeyModifiers::NONE)),
        Some(Action::StartPalette)
    );
    assert_eq!(
        key_action(
            &app,
            KeyEvent::new(KeyCode::Char('l'), KeyModifiers::CONTROL)
        ),
        Some(Action::Redraw)
    );
    for (key, expected) in [
        ('m', Action::ViewLog),
        ('J', Action::StepCommit(1)),
        ('K', Action::StepCommit(-1)),
        (' ', Action::Page(1)),
        ('r', Action::ViewRefs),
        ('s', Action::ViewStatus),
        ('t', Action::ViewTree),
        ('b', Action::ViewBlame),
        ('z', Action::ViewStash),
        ('v', Action::Mark),
        ('c', Action::StartCompare),
    ] {
        assert_eq!(
            key_action(&app, KeyEvent::new(KeyCode::Char(key), KeyModifiers::NONE)),
            Some(expected)
        );
    }
    app.apply_error(
        RequestKind::History,
        &crate::git::GitError::Timeout("history"),
    );
    assert_eq!(
        key_action(&app, KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)),
        Some(Action::DismissErrors)
    );
    assert_eq!(
        key_action(&app, KeyEvent::new(KeyCode::Char('r'), KeyModifiers::NONE)),
        Some(Action::RetryFailed)
    );
}

#[test]
fn pickers_accept_readline_steps_and_clear_while_letters_stay_text() {
    let mut app = app();
    let ctrl = |c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL);
    let _ = app.update(Action::StartPalette, 10);
    assert_eq!(key_action(&app, ctrl('n')), Some(Action::PaletteMove(1)));
    assert_eq!(key_action(&app, ctrl('k')), Some(Action::PaletteMove(-1)));
    assert_eq!(
        key_action(&app, KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE)),
        Some(Action::PaletteMove(1))
    );
    assert_eq!(
        key_action(&app, KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE)),
        Some(Action::SearchInput('n'))
    );
    let _ = app.update(Action::SearchInput('t'), 10);
    let _ = app.update(Action::SearchInput('g'), 10);
    assert_eq!(key_action(&app, ctrl('u')), Some(Action::SearchClear));
    let _ = app.update(Action::SearchClear, 10);
    assert!(matches!(&app.overlay, Overlay::Palette { draft, selected: 0 } if draft.is_empty()));
}

#[test]
fn help_is_a_launcher_for_the_keys_it_lists() {
    let mut app = app();
    let _ = app.update(Action::ToggleHelp, 10);
    assert_eq!(app.overlay, Overlay::Help);
    assert_eq!(
        key_action(&app, KeyEvent::new(KeyCode::Char(':'), KeyModifiers::NONE)),
        Some(Action::StartPalette)
    );
    let _ = app.update(Action::StartPalette, 10);
    assert!(matches!(app.overlay, Overlay::Palette { .. }));

    app.overlay = Overlay::None;
    let _ = app.update(Action::ToggleHelp, 10);
    let _ = app.update(Action::ViewRefs, 10);
    assert_eq!(app.overlay, Overlay::None);
    assert_eq!(app.view, View::Refs);

    let _ = app.update(Action::ToggleHelp, 10);
    let _ = app.update(Action::Quit, 10);
    assert_eq!(
        app.overlay,
        Overlay::None,
        "q closes help instead of quitting"
    );
    assert!(!app.should_quit);
}
