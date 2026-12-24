use super::*;
fn sample() -> Float {
    let ctx = Context::default();
    crate::style::setup(&ctx);
    let mut f = Float::new(&ctx);
    f.cfg = Settings::default();
    f.draft = f.cfg.clone();
    f.selected("Read this sentence.".into(), (100, 80), false);
    f
}
fn click(f: &mut Float, x: f32, y: f32) {
    let c = f.tx.1.clone();
    for down in [true, false] {
        let (size, radius) = f.view.size(f.height);
        let point = pos2(x, y);
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            events: vec![
                Event::PointerMoved(point),
                Event::PointerButton {
                    pos: point,
                    pressed: down,
                    button: PointerButton::Primary,
                    modifiers: Modifiers::default(),
                },
            ],
            focused: true,
            ..Default::default()
        };
        let _ = c.run(input, |ctx| {
            CentralPanel::default()
                .frame(Frame::NONE)
                .show(ctx, |ui| f.draw(ui, size, radius));
        });
    }
}
#[test]
fn selection_waits_for_user_and_clears() {
    let mut f = sample();
    assert_eq!(f.view, View::Bar);
    assert!(!f.working);
    assert!(f.rx.try_recv().is_err());
    f.signal(Signal::Outside);
    assert_eq!(f.view, View::Dot);
    assert!(f.source.is_empty());
}
#[test]
fn pin_protects_card_and_escape_dismisses() {
    let mut f = sample();
    f.memo
        .push((Provider::Google, Target::Zh, false, "请读这句话。".into()));
    click(&mut f, 55., 18.);
    assert_eq!(f.view, View::Text);
    assert_eq!(f.body, "请读这句话。");
    click(&mut f, 295., 24.);
    assert!(f.pinned);
    f.signal(Signal::Outside);
    f.signal(Signal::Show("unrelated".into(), (85, 34), false, 0));
    assert_eq!(f.body, "请读这句话。");
    f.signal(Signal::Escape);
    assert!(f.body.is_empty());
    assert!(f.memo.is_empty());
}
#[test]
fn results_are_scoped_to_one_request() {
    let mut f = sample();
    let old = f.generation;
    f.selected("fresh".into(), (220, 50), false);
    f.handle(Message::Done(old, Ok("stale".into())));
    f.handle(Message::Part(old, "stale".into()));
    assert!(f.body.is_empty());
    f.handle(Message::Read(old, Ok("old pixels".into())));
    assert_eq!(f.source, "fresh");
    f.handle(Message::Subtitle(
        f.generation,
        9,
        "latest".into(),
        Ok("新".into()),
    ));
    f.handle(Message::Subtitle(
        f.generation,
        8,
        "late".into(),
        Ok("旧".into()),
    ));
    assert_eq!(f.body, "新");
}
#[test]
fn ocr_and_audio_require_separate_actions() {
    let mut f = sample();
    f.handle(Message::Read(f.generation, Ok("From an image".into())));
    assert_eq!(f.view, View::Editor);
    assert!(!f.working);
    f.confirm();
    assert_eq!(f.view, View::Confirm);
    assert!(!f.ready);
    click(&mut f, 191., 183.);
    assert_eq!(f.view, View::Dot);
}
#[test]
fn one_time_direct_translation() {
    let mut f = sample();
    f.cfg.deepseek = "fixture".into();
    f.memo
        .push((Provider::Google, Target::Zh, false, "常用".into()));
    f.memo
        .push((Provider::DeepSeek, Target::Zh, false, "一次".into()));
    click(&mut f, 52., 18.);
    click(&mut f, 63., 155.);
    assert_eq!(f.view, View::Engines);
    click(&mut f, 53., 198.);
    assert_eq!(f.body, "一次");
    assert_eq!(f.cfg.provider, Provider::Google);
    f.close();
    assert_eq!(f.active(), Provider::Google);
}
#[test]
fn offline_keeps_explanation_local() {
    let mut f = sample();
    f.cfg.provider = Provider::Offline;
    f.ask(true);
    assert_eq!(f.view, View::Editor);
    assert!(!f.working);
    assert!(f.err.contains("离线"));
}
#[test]
fn consecutive_drags_replace_the_bar_without_sending_text() {
    let mut f = sample();
    for n in 0..100 {
        let id = f.opts.invalidate();
        f.signal(Signal::Outside);
        let at = (180 + n * 2, 200 + n);
        let text = format!("sentence {n}");
        f.signal(Signal::Show(text.clone(), at, false, id));
        assert_eq!(f.view, View::Bar);
        assert_eq!(f.source, text);
        assert!(matches!(f.position, Place::Toolbar(pos) if pos == at));
        assert!(!f.working);
        assert!(f.memo.is_empty());
        assert!(f.rx.try_recv().is_err());
        if n > 0 {
            f.handle(Message::Input(Signal::Show(
                "old".into(),
                (0, 0),
                false,
                id - 1,
            )));
            f.handle(Message::Input(Signal::NoSelection(id - 1)));
            assert_eq!(f.view, View::Bar);
            assert_eq!(f.source, text);
        }
    }
    f.opts.invalidate();
    f.signal(Signal::Outside);
    f.handle(Message::Input(Signal::Show(
        "late".into(),
        (0, 0),
        false,
        100,
    )));
    assert_eq!(f.view, View::Dot);
    assert!(f.source.is_empty());
}

#[test]
fn tray_and_relaunch_reuse_the_same_settings_draft() {
    let mut f = sample();
    f.goto(View::Menu);
    f.handle(Message::TrayOpened);
    assert_eq!(f.view, View::Dot);
    f.settings(1);
    let original = f.cfg.exclude.clone();
    f.draft.exclude = "unsaved.exe".into();
    for _ in 0..3 {
        f.handle(Message::TrayOpened);
        f.handle(Message::Command(Action::Settings));
        f.handle(Message::Wake);
        f.command(Action::Hide);
        assert_eq!(f.view, View::Options);
        assert_eq!(f.tab, 1);
        assert_eq!(f.last, View::Dot);
        assert!(f.raise);
    }
    f.set_auto(false, |saved| {
        assert_eq!(saved.exclude, original);
        assert!(!saved.auto);
        Ok(())
    });
    assert!(!f.cfg.auto && !f.draft.auto && !f.opts.enabled.load(Ordering::Acquire));
    assert_eq!(f.draft.exclude, "unsaved.exe");
    f.signal(Signal::Escape);
    assert_eq!(f.view, View::Dot);
    assert_eq!(f.draft.exclude, original);
    assert!(!f.cfg.auto);
}

#[test]
fn tray_returns_to_the_hidden_window_and_respects_capture() {
    let mut f = sample();
    f.command(Action::Hide);
    assert_eq!(f.view, View::Hidden);
    f.command(Action::Settings);
    assert_eq!(f.view, View::Options);
    f.back();
    assert_eq!(f.view, View::Hidden);
    assert!(!f.opts.enabled.load(Ordering::Acquire));
    f.command(Action::Show);
    assert_eq!(f.view, View::Dot);
    assert!(f.opts.enabled.load(Ordering::Acquire));
    for active in [View::Picking, View::Reading, View::Live] {
        f.goto(active);
        f.command(Action::Settings);
        f.command(Action::Hide);
        f.command(Action::Show);
        assert_eq!(f.view, active);
    }
}

#[test]
fn a_failed_pause_cannot_change_the_saved_settings_or_discard_edits() {
    let mut f = sample();
    f.editor();
    f.command(Action::Settings);
    f.draft.exclude = "draft.exe".into();
    f.set_auto(false, |_| Err("write failed".into()));
    assert!(f.cfg.auto && f.draft.auto);
    assert_eq!(f.settings_error, "write failed");
    assert_eq!(f.draft.exclude, "draft.exe");
    f.set_auto(false, |_| {
        panic!("must not overwrite an unreadable profile")
    });
    f.back();
    assert_eq!(f.view, View::Editor);
    assert_eq!(f.source, "Read this sentence.");
}
