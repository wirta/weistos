use super::*;
const BLACK: Rgb = [0; 3];

#[test]
fn background_is_saved_without_painting_over_ink_or_exporting_it() {
    let mut s = Studio::new();
    s.art = face();
    let svg = s.art.svg();
    s.grid = true;
    s.background([10, 20, 30]);
    assert!(!s.grid);
    assert_eq!(s.art.svg(), svg);
    assert_eq!(pixel(&s.art, 15, 45), [0, 0, 0, 255]);
    assert_eq!(pixel(&s.art, 45, 45), [0; 4]);
    let mut data = serde_json::to_value(&s.art).unwrap();
    assert_eq!(
        serde_json::from_value::<Art>(data.clone())
            .unwrap()
            .background,
        [10, 20, 30]
    );
    data.as_object_mut().unwrap().remove("background");
    assert_eq!(
        serde_json::from_value::<Art>(data).unwrap().background,
        [255; 3]
    );
    s.history(false);
    assert_eq!(s.art.background, [255; 3]);
}

#[test]
fn resizing_preserves_marks_and_is_undoable() {
    let mut s = Studio::new();
    s.art = face();
    s.resize([50, 60]);
    assert_eq!(s.art.size, [50, 60]);
    assert_eq!(pixel(&s.art, 15, 45), [0, 0, 0, 255]);
    s.history(false);
    assert_eq!(s.art.size, [100, 100]);
    s.history(true);
    s.resize([140, 120]);
    assert_eq!(pixel(&s.art, 85, 45), [0, 0, 0, 255]);
}
const RED: Rgb = [255, 0, 0];

fn face() -> Art {
    let mut a = Art::new([100, 100]);
    let points = [[15., 15.], [85., 15.], [85., 85.], [15., 85.], [15., 15.]];
    for p in points.windows(2) {
        a.layer().paint(line(p[0], p[1], 6.), Some(BLACK), true)
    }
    a
}
fn pixel(a: &Art, x: u32, y: u32) -> [u8; 4] {
    let p = a.raster(a.size, 1., [0., 0.]).pixel(x, y).unwrap();
    [p.red(), p.green(), p.blue(), p.alpha()]
}

#[test]
fn shade_intersects_only_seeded_area() {
    let mut a = face();
    a.layer()
        .paint(line([50., 15.], [50., 85.], 6.), Some(BLACK), true);
    a.layers.push(Layer::new(2));
    a.active = 1;
    let area = a.enclosed([30., 45.]).unwrap();
    let part = shade(&area, &[[30., 45.], [98., 45.], [98., 98.], [30., 98.]]);
    a.layer().paint(part, Some(RED), false);
    assert_eq!(pixel(&a, 35, 60), [255, 0, 0, 255]);
    assert_eq!(pixel(&a, 35, 40), [0; 4]);
    assert_eq!(pixel(&a, 63, 60), [0; 4]);
    assert_eq!(pixel(&a, 35, 93), [0; 4]);
    assert_eq!(pixel(&a, 50, 60), [0, 0, 0, 255]);
    assert!(a.enclosed([35., 60.]).is_some());
    a.layers[0].visible = false;
    assert!(a.enclosed([35., 60.]).is_none());
}
#[test]
fn gap_and_exterior_reject_fill() {
    let mut a = face();
    assert!(a.enclosed([8., 8.]).is_none());
    assert!(a.enclosed([15., 45.]).is_none());
    a.layer()
        .paint(line([44., 10.], [44., 23.], 5.), None, true);
    assert!(a.enclosed([40., 40.]).is_none());
}
#[test]
fn erasing_reveals_underlying_layer_and_exports_transparency() {
    let mut a = face();
    a.layers.push(Layer::new(2));
    a.active = 1;
    a.layer()
        .paint(line([50., 0.], [50., 100.], 10.), Some(RED), true);
    a.layer()
        .paint(line([50., 10.], [50., 50.], 13.), None, true);
    assert_eq!(pixel(&a, 50, 15), [0, 0, 0, 255]);
    assert_eq!(pixel(&a, 50, 35), [0; 4]);
    assert_eq!(pixel(&a, 50, 76), [255, 0, 0, 255]);
    a.layers[0].visible = false;
    let svg = a.svg();
    assert!(!svg.contains("<image") && !svg.contains("#000000") && svg.contains("<path"));
    let png = a.raster(a.size, 1., [0., 0.]).encode_png().unwrap();
    assert_eq!(
        tiny_skia::Pixmap::decode_png(&png)
            .unwrap()
            .pixel(50, 15)
            .unwrap()
            .alpha(),
        0
    );
    let reopened: Art = serde_json::from_slice(&serde_json::to_vec(&a).unwrap()).unwrap();
    assert!(reopened.valid());
    assert_eq!(pixel(&reopened, 50, 76), [255, 0, 0, 255]);
}
#[test]
fn move_only_selected_portion_and_undo() {
    let mut s = Studio::new();
    s.art = face();
    let r = Rect::from_min_max(pos2(30., 4.), pos2(60., 22.));
    s.drag = Some(Drag {
        action: Action::Move(r, false),
        start: pos2(40., 12.),
        end: pos2(40., 42.),
        right: false,
    });
    s.finish();
    assert_eq!(pixel(&s.art, 40, 15), [0; 4]);
    assert_eq!(pixel(&s.art, 40, 45), [0, 0, 0, 255]);
    assert_eq!(pixel(&s.art, 64, 15), [0, 0, 0, 255]);
    s.history(false);
    assert_eq!(pixel(&s.art, 40, 15), [0, 0, 0, 255]);
    s.history(true);
    assert_eq!(pixel(&s.art, 40, 15), [0; 4]);
}
#[test]
fn workspace_fits_compact_windows_and_preserves_manual_zoom() {
    let ctx = Context::default();
    interface::style(&ctx);
    let mut studio = Studio::new();
    let render = |s: &mut Studio, width: f32| {
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 600.))),
                ..Default::default()
            },
            |ctx| s.workspace(ctx),
        );
        s.view.unwrap().1
    };
    let large = render(&mut studio, 1280.);
    let small = render(&mut studio, 860.);
    assert!(small.width() < large.width() && small.left() > 280. && small.right() < 860.);
    studio.collapsed = true;
    let expanded = render(&mut studio, 860.);
    assert!(expanded.width() > small.width());
    studio.fit = false;
    studio.zoom = 1.5;
    studio.collapsed = false;
    render(&mut studio, 860.);
    assert_eq!(studio.zoom, 1.5);
}

#[test]
fn window_controls_and_canvas_fit_are_independent() {
    let ctx = Context::default();
    interface::style(&ctx);
    let mut studio = Studio::new();
    studio.fit = false;
    let mut time = 0.;
    let mut frame = |events: Vec<Event>| {
        // Leave distinct gestures outside egui's global triple-click interval.
        time += if events.is_empty() { 1.0 } else { 0.05 };
        let output = ctx.run(
            RawInput {
                time: Some(time),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 840.))),
                events,
                ..Default::default()
            },
            |ctx| studio.workspace(ctx),
        );
        (
            output.viewport_output[&ViewportId::ROOT].commands.clone(),
            studio.fit,
        )
    };
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(vec![]);
    let full = pos2(1248., 813.);
    frame(vec![Event::PointerMoved(full), button(full, true)]);
    let (commands, fit) = frame(vec![button(full, false)]);
    assert!(fit);
    assert!(commands.contains(&ViewportCommand::Fullscreen(true)));
    frame(vec![]);
    let exit = pos2(1250., 810.);
    frame(vec![Event::PointerMoved(exit), button(exit, true)]);
    let (commands, fit) = frame(vec![button(exit, false)]);
    assert!(commands.contains(&ViewportCommand::Fullscreen(false)));
    assert!(!fit);
    frame(vec![]);
    let fit_button = pos2(402., 813.);
    frame(vec![
        Event::PointerMoved(fit_button),
        button(fit_button, true),
    ]);
    let (commands, fit) = frame(vec![button(fit_button, false)]);
    assert!(fit);
    assert!(!commands.contains(&ViewportCommand::Fullscreen(true)));
    frame(vec![]);
    let header = pos2(490., 31.);
    frame(vec![Event::PointerMoved(header), button(header, true)]);
    frame(vec![button(header, false)]);
    frame(vec![button(header, true)]);
    let (commands, _) = frame(vec![button(header, false)]);
    assert!(commands.contains(&ViewportCommand::Maximized(true)));
    frame(vec![Event::PointerMoved(header), button(header, true)]);
    let (commands, _) = frame(vec![Event::PointerMoved(header + vec2(30., 25.))]);
    assert!(commands.contains(&ViewportCommand::StartDrag));
    frame(vec![button(header, false)]);
    let edge = pos2(1279., 839.);
    let (commands, _) = frame(vec![Event::PointerMoved(edge), button(edge, true)]);
    assert!(commands.contains(&ViewportCommand::BeginResize(
        eg::viewport::ResizeDirection::SouthEast
    )));
}

#[test]
fn fullscreen_fills_the_frame_and_escape_restores_the_editor() {
    let ctx = Context::default();
    let mut studio = Studio::new();
    studio.fit = false;
    studio.zoom = 1.75;
    studio.pan = vec2(23., -14.);
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(800., 600.));
    let mut input = RawInput {
        screen_rect: Some(screen),
        ..Default::default()
    };
    input
        .viewports
        .get_mut(&ViewportId::ROOT)
        .unwrap()
        .maximized = Some(true);
    let output = ctx.run(input, |ctx| {
        studio.toggle_fullscreen(ctx);
        studio.workspace(ctx);
    });
    let commands = &output.viewport_output[&ViewportId::ROOT].commands;
    assert!(commands.windows(2).any(|p| p
        == [
            ViewportCommand::Maximized(false),
            ViewportCommand::Fullscreen(true)
        ]));
    assert_eq!(studio.view.unwrap().1, screen);
    studio.selection = Some(screen);
    studio.drag = Some(Drag {
        start: Pos2::ZERO,
        end: pos2(20., 20.),
        action: Action::Line,
        right: false,
    });
    let output = ctx.run(
        RawInput {
            events: vec![Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            ..Default::default()
        },
        |ctx| studio.keys(ctx),
    );
    let commands = &output.viewport_output[&ViewportId::ROOT].commands;
    assert!(commands.windows(2).any(|p| p
        == [
            ViewportCommand::Fullscreen(false),
            ViewportCommand::Maximized(true)
        ]));
    assert!(studio.windowed.is_none() && studio.drag.is_none() && studio.selection.is_none());
    assert!(studio.art.layer().marks.is_empty());
    assert!(!studio.fit);
    assert_eq!(studio.zoom, 1.75);
    assert_eq!(studio.pan, vec2(23., -14.));
}

#[test]
fn canvas_pointer_preview_commit_and_erase() {
    let mut s = Studio::new();
    s.art = Art::new([100, 100]);
    s.fit = false;
    let ctx = Context::default();
    let frame = |s: &mut Studio, events| {
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(200., 200.))),
                events,
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default().show(ctx, |ui| s.canvas(ui));
            },
        );
    };
    let a = pos2(60., 100.);
    let b = pos2(140., 100.);
    let button = |pos, button, pressed| Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(&mut s, vec![Event::PointerMoved(a)]);
    frame(
        &mut s,
        vec![
            button(a, PointerButton::Primary, true),
            Event::PointerMoved(b),
        ],
    );
    assert!(s.drag.is_some() && s.art.layer().marks.is_empty());
    frame(&mut s, vec![button(b, PointerButton::Primary, false)]);
    assert_eq!(pixel(&s.art, 50, 50)[3], 255);
    frame(
        &mut s,
        vec![
            button(b, PointerButton::Secondary, true),
            button(a, PointerButton::Secondary, false),
        ],
    );
    assert_eq!(pixel(&s.art, 50, 50)[3], 0);
}

#[test]
fn wheel_shortcuts_keep_the_point_under_the_cursor() {
    let mut s = Studio::new();
    s.fit = false;
    let ctx = Context::default();
    let cursor = pos2(150., 80.);
    let mut page = Rect::NOTHING;
    for modifiers in [Modifiers::COMMAND, Modifiers::ALT] {
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(200., 200.))),
                events: vec![
                    Event::PointerMoved(cursor),
                    Event::MouseWheel {
                        delta: vec2(0., 1.),
                        modifiers,
                        unit: MouseWheelUnit::Line,
                    },
                ],
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    page = s.pointer(ui, ui.max_rect(), true);
                });
            },
        );
    }
    assert!(s.zoom > 1.);
    assert_eq!(s.width, 9.);
    assert!(((cursor - page.min) / s.zoom - vec2(850., 580.)).length() < 0.001);
}

#[test]
fn closed_outline_supports_repeated_fills_around_interior_details() {
    let mut a = face();
    a.layer()
        .paint(line([40., 40.], [40., 40.], 10.), Some(BLACK), true);
    for color in [BLACK, RED] {
        let area = a.enclosed([50., 50.]).unwrap();
        a.layer().paint(area, Some(color), false);
    }
    assert_eq!(pixel(&a, 40, 40), [0, 0, 0, 255]);
    assert_eq!(pixel(&a, 50, 50), [255, 0, 0, 255]);
    assert_eq!(pixel(&a, 10, 10), [0; 4]);
}
