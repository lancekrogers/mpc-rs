use super::*;
use egui::{
    Event, Key, Modifiers, PointerButton, RawInput, TouchDeviceId, TouchId, TouchPhase, pos2, vec2,
};

fn app() -> PadApp {
    let (session, kit) = Session::bundled().unwrap();
    PadApp::new(&kit, session, Audio::Failed("test".into()), true)
}

fn raw(events: Vec<Event>) -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 800.0))),
        events,
        ..RawInput::default()
    }
}

fn frame(ctx: &egui::Context, app: &mut PadApp, events: Vec<Event>) {
    ctx.run_ui(raw(events), |ui| app.show(ui))
        .drop_without_applying_deltas();
}

fn touch(id: u64, phase: TouchPhase, pos: egui::Pos2) -> Event {
    Event::Touch {
        device_id: TouchDeviceId(3),
        id: TouchId(id),
        phase,
        pos,
        force: None,
    }
}

#[test]
fn two_fingers_through_a_real_context_play_two_pads() {
    let ctx = egui::Context::default();
    let mut app = app();
    frame(&ctx, &mut app, vec![]);
    let rects = *app.pad_rects();
    assert!(rects.iter().all(|r| r.width() > 50.0));
    let a = rects[0].center();
    let b = rects[13].center();
    let events = vec![
        touch(1, TouchPhase::Start, a),
        Event::PointerMoved(a),
        Event::PointerButton {
            pos: a,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        },
        touch(2, TouchPhase::Start, b),
    ];
    frame(&ctx, &mut app, events);
    let pads: Vec<_> = app.played.iter().map(|h| h.pad).collect();
    assert_eq!(pads, vec![0, 13]);
    assert_eq!(app.probe().max_simultaneous, 2);
    assert_eq!(app.probe().pointer_ignored, 1);
    let lines = probe_lines(app.probe(), &app.audio, "k");
    assert!(
        lines[0].contains("active 2") && lines[0].contains("max together 2"),
        "{}",
        lines[0]
    );
    assert!(
        lines[2].contains("#2") && lines[2].contains("pad 14"),
        "{}",
        lines[2]
    );
    assert_eq!(lines.len(), PROBE_ROWS);
    assert_eq!(lines[4], "AUDIO   off");
    assert_eq!(lines[6], "NOTE    test");
}

#[test]
fn velocity_follows_where_the_finger_lands() {
    let ctx = egui::Context::default();
    let mut app = app();
    frame(&ctx, &mut app, vec![]);
    let r = app.pad_rects()[5];
    let top = pos2(r.center().x, r.top() + 1.0);
    let bottom = pos2(r.center().x, r.bottom() - 1.0);
    let events = vec![
        touch(1, TouchPhase::Start, top),
        touch(2, TouchPhase::Start, bottom),
    ];
    frame(&ctx, &mut app, events);
    assert!(app.played[0].velocity > 120, "{:?}", app.played);
    assert!(
        app.played[1].velocity < mpc_core::expression::AUDIBLE_FLOOR + 5,
        "{:?}",
        app.played
    );
}

#[test]
fn the_readout_fits_the_window_with_large_counters_and_a_long_error() {
    for size in [vec2(900.0, 700.0), vec2(960.0, 600.0), vec2(640.0, 400.0)] {
        let ctx = egui::Context::default();
        let long = "x".repeat(300);
        let (session, kit) = Session::bundled().unwrap();
        let mut app = PadApp::new(&kit, session, Audio::Failed(long), true);
        app.probe.touch_starts = 1_234_567;
        app.probe.mouse_presses = 1_234_567;
        app.probe.key_presses = 1_234_567;
        app.probe.hits = 12_345_678;
        app.probe.pointer_ignored = 1_234_567;
        app.probe.touch_cancels = 1_234_567;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
            ..RawInput::default()
        };
        ctx.run_ui(input, |ui| app.show(ui))
            .drop_without_applying_deltas();
        let (widest, avail) = app.readout_fit;
        assert!(
            widest > 0.0 && widest <= avail + 0.5,
            "{size:?}: {widest} > {avail}"
        );
    }
}

#[test]
fn the_save_button_and_ctrl_s_save_without_playing_a_pad() {
    let ctx = egui::Context::default();
    let mut app = app();
    frame(&ctx, &mut app, vec![]);
    assert!(app.session.message.starts_with("bundled kit"));
    let i = BAR.iter().position(|(c, _)| *c == Control::Save).unwrap();
    let save = app.bar[i].center();
    frame(&ctx, &mut app, vec![touch(1, TouchPhase::Start, save)]);
    assert!(
        app.session.message.starts_with("not saved"),
        "{}",
        app.session.message
    );
    app.session.message.clear();
    let ctrl_s = Event::Key {
        key: egui::Key::S,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::CTRL,
    };
    frame(
        &ctx,
        &mut app,
        vec![touch(1, TouchPhase::End, save), ctrl_s],
    );
    assert!(app.session.message.starts_with("not saved"));
    assert!(app.played.is_empty(), "{:?}", app.played);
}

#[test]
fn transport_buttons_and_keys_send_commands_and_play_no_pad() {
    let ctx = egui::Context::default();
    let mut app = app();
    frame(&ctx, &mut app, vec![]);
    let at = |c: Control| app.bar[BAR.iter().position(|(b, _)| *b == c).unwrap()].center();
    let (rec, metro, tempo) = (
        at(Control::Record),
        at(Control::Metronome),
        at(Control::TempoUp),
    );
    let bpm = app.session.project.bpm;
    frame(
        &ctx,
        &mut app,
        vec![
            touch(1, TouchPhase::Start, rec),
            touch(1, TouchPhase::End, rec),
        ],
    );
    assert!(
        app.session.message.contains("no audio"),
        "{}",
        app.session.message
    );
    frame(
        &ctx,
        &mut app,
        vec![
            touch(2, TouchPhase::Start, metro),
            touch(2, TouchPhase::End, metro),
        ],
    );
    let click = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(
        &ctx,
        &mut app,
        vec![Event::PointerMoved(tempo), click(tempo, true)],
    );
    frame(&ctx, &mut app, vec![click(tempo, false)]);
    let key = |key, modifiers| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    frame(
        &ctx,
        &mut app,
        vec![
            key(Key::Space, Modifiers::NONE),
            key(Key::R, Modifiers::CTRL),
            key(Key::Z, Modifiers::SHIFT),
            Event::Text("T".into()),
        ],
    );
    let kinds: Vec<String> = app
        .sent
        .iter()
        .map(|c| {
            format!("{c:?}")
                .split([' ', '(', '{'])
                .next()
                .unwrap()
                .to_string()
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "Record",
            "Configure",
            "Warps",
            "Bpm",
            "Play",
            "Record",
            "Configure"
        ],
        "{kinds:?}"
    );
    assert_eq!(app.session.project.bpm, bpm + 1.0);
    assert!(app.played.is_empty(), "{:?}", app.played);
}

fn null_app(dir: &std::path::Path) -> PadApp {
    let (mut session, kit) = Session::open(dir).unwrap();
    session.project.bpm = 120.0;
    session.project.sequences[0].bars = 1;
    session.project.sequences[0].events.clear();
    let player = mpc_core::Player::new(kit.clone(), &session.project, 44_100);
    let (controller, backend) = mpc_audio::NullBackend::new(player, 2);
    PadApp::new(
        &kit,
        session,
        Audio::Null {
            controller,
            backend: Box::new(backend),
        },
        false,
    )
}

fn pull(app: &mut PadApp, frames: usize) {
    if let Audio::Null { backend, .. } = &mut app.audio {
        for _ in 0..frames.div_ceil(512) {
            backend.pull(512);
        }
    }
}

#[test]
fn the_whole_app_records_a_take_by_touch_and_saves_it() {
    let dir = std::env::temp_dir().join(format!("mpc-rs-app-null-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let ctx = egui::Context::default();
    let mut app = null_app(&dir);
    frame(&ctx, &mut app, vec![]);
    let at =
        |app: &PadApp, c: Control| app.bar[BAR.iter().position(|(b, _)| *b == c).unwrap()].center();
    let tap = |id, pos| {
        vec![
            touch(id, TouchPhase::Start, pos),
            touch(id, TouchPhase::End, pos),
        ]
    };
    let ev = tap(1, at(&app, Control::Record));
    frame(&ctx, &mut app, ev);
    pull(&mut app, 256);
    frame(&ctx, &mut app, vec![]);
    assert_eq!(app.fit[0].0, transport::ARMED);
    let ev = tap(2, at(&app, Control::PlayStop));
    frame(&ctx, &mut app, ev);
    pull(&mut app, 22_050);
    frame(&ctx, &mut app, vec![]);
    assert_eq!(app.fit[0].0, transport::RECORDING);
    let pad = app.pad_rects()[4].center();
    frame(&ctx, &mut app, vec![touch(3, TouchPhase::Start, pad)]);
    pull(&mut app, 512);
    frame(&ctx, &mut app, vec![touch(3, TouchPhase::End, pad)]);
    pull(&mut app, 512);
    let ev = tap(4, at(&app, Control::Stop));
    frame(&ctx, &mut app, ev);
    pull(&mut app, 256);
    frame(&ctx, &mut app, vec![]);
    let ev = tap(5, at(&app, Control::Save));
    frame(&ctx, &mut app, ev);
    assert!(
        app.session.message.starts_with("saved"),
        "{}",
        app.session.message
    );
    let ev = &app.session.project.sequences[0].events;
    assert_eq!(ev.len(), 1, "{ev:?}");
    assert_eq!(ev[0].pad, 4);
    assert!((ev[0].tick as i64 - 960).abs() < 40, "{ev:?}");
    let (again, _) = Session::open(&dir).unwrap();
    assert_eq!(again.project.sequences[0], app.session.project.sequences[0]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn transport_text_has_glyphs_and_fits_wide_small_and_portrait_windows() {
    let dir = std::env::temp_dir().join(format!("mpc-rs-app-fit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for size in [
        vec2(1280.0, 800.0),
        vec2(640.0, 400.0),
        vec2(400.0, 800.0),
        vec2(320.0, 568.0),
    ] {
        let ctx = egui::Context::default();
        let mut app = null_app(&dir);
        let run = |app: &mut PadApp, ctx: &egui::Context| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
                ..RawInput::default()
            };
            ctx.run_ui(input, |ui| app.show(ui))
                .drop_without_applying_deltas();
        };
        run(&mut app, &ctx);
        if let Audio::Null { controller, .. } = &mut app.audio {
            controller.send(Command::Record(Some(true)));
            controller.send(Command::Play { cont: false });
        }
        app.session.project.metronome = mpc_core::project::Metronome::Record;
        app.session.project.count_in = true;
        pull(&mut app, 512);
        run(&mut app, &ctx);
        for (text, w, room, font) in &app.fit {
            assert!(w <= &(room + 0.5), "{size:?}: {text:?} {w} > {room}");
            assert!(*font >= 9.0, "{size:?}: {text:?} drawn at {font}");
            let id = FontId::proportional(*font);
            assert!(ctx.fonts_mut(|f| f.has_glyphs(&id, text)), "{text:?}");
        }
        let states = [
            None,
            Some(Transport::default()),
            Some(Transport {
                playing: true,
                queued: Some(2),
                ..Transport::default()
            }),
            Some(Transport {
                armed: true,
                ..Transport::default()
            }),
            Some(Transport {
                count_in: true,
                ..Transport::default()
            }),
        ];
        for t in states {
            let text = transport::banner(t.as_ref()).0;
            let pos = t
                .map(|t| transport::position(&t, &app.session.project))
                .unwrap_or_default();
            let id = FontId::proportional(12.0);
            assert!(
                ctx.fonts_mut(|f| f.has_glyphs(&id, text) && f.has_glyphs(&id, &pos)),
                "{text} {pos}"
            );
        }
        for (_, label) in BAR {
            assert!(
                ctx.fonts_mut(|f| f.has_glyphs(&FontId::proportional(12.0), label)),
                "{label}"
            );
        }
        assert!(
            app.pad_rects().iter().all(|r| r.width() >= 40.0),
            "{size:?}: pads"
        );
        for r in &app.bar {
            assert!(
                r.width() >= 40.0 && r.height() >= 24.0,
                "{size:?}: button {r:?}"
            );
        }
    }
}

#[test]
fn a_stored_take_plays_from_its_pad_without_reopening() {
    let dir = std::env::temp_dir().join(format!("mpc-rs-app-take-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let ctx = egui::Context::default();
    let mut app = null_app(&dir);
    frame(&ctx, &mut app, vec![]);
    let pad = 5;
    let take = mpc_core::record::Take {
        rate: 44_100,
        l: vec![0.25; 3000],
        r: vec![0.25; 3000],
        reason: mpc_core::record::StopReason::Manual,
        pre_roll: 0,
        dropped_frames: 0,
        xruns: 0,
        peak: 0.25,
    };
    crate::capture::store(&mut app.session, &mut app.kit, pad, &take, "rec").unwrap();
    frame(&ctx, &mut app, vec![]);
    assert!(
        app.pad_names[pad].starts_with("rec"),
        "{}",
        app.pad_names[pad]
    );
    pull(&mut app, 512);
    let Audio::Null {
        controller,
        backend,
    } = &mut app.audio
    else {
        unreachable!()
    };
    controller.collect_trash();
    controller.hit(pad, 127);
    let out = backend.pull(512);
    let left: Vec<f32> = out.chunks(2).map(|f| f[0]).collect();
    assert!(left[100] > 0.05, "the take plays: {}", left[100]);
    assert!(
        left[100..400].iter().all(|&x| x == left[100]),
        "the steady take, not the kit's old sample"
    );
    assert_eq!(controller.status().leaked(), 0);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_resample_plays_from_its_pad_as_the_saved_project_does() {
    let dir = std::env::temp_dir().join(format!("mpc-rs-app-resample-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let ctx = egui::Context::default();
    let mut app = null_app(&dir);
    for (tick, pad) in [(0, 0), (480, 1), (960, 2)] {
        app.session.project.sequences[0]
            .insert(mpc_core::project::NoteEvent::new(tick, pad, 110, 240));
    }
    frame(&ctx, &mut app, vec![]);
    let pad = 9;
    let note = crate::capture::resample(&mut app.session, &mut app.kit, 0, pad).unwrap();
    assert!(note.contains("./samples/resample-seq1.wav"), "{note}");
    assert!(dir.join("samples/resample-seq1.wav").is_file());
    assert!(app.session.dirty);
    frame(&ctx, &mut app, vec![]);
    assert_eq!(app.pad_names[pad], "resample-seq1");
    pull(&mut app, 512);
    let Audio::Null {
        controller,
        backend,
    } = &mut app.audio
    else {
        unreachable!()
    };
    controller.collect_trash();
    controller.hit(pad, 127);
    let live = backend.pull(4096);
    assert!(live.iter().any(|&x| x.abs() > 0.01));
    assert_eq!(controller.status().leaked(), 0);

    app.session.save().unwrap();
    let (reopened, kit) = Session::open(&dir).unwrap();
    assert_eq!(reopened.project.pads[pad].chop.points, vec![0.0]);
    let mut player = mpc_core::Player::new(kit, &reopened.project, 44_100);
    let (mut l, mut r) = (vec![0.0f32; 4096], vec![0.0f32; 4096]);
    player.hit(pad, 127);
    player.render(&mut l, &mut r);
    let saved: Vec<f32> = l.iter().zip(&r).flat_map(|(a, b)| [*a, *b]).collect();
    assert_eq!(
        live, saved,
        "the live pad plays what the saved project plays"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
