//! Window chrome. Keep gestures, document edits and rendering in Studio and Art.
use super::*;

pub(super) const DARK: Color32 = Color32::from_rgb(16, 17, 18);
pub(super) const ACCENT: Color32 = Color32::from_rgb(127, 136, 246);
const PANEL: Color32 = Color32::from_rgb(22, 23, 24);
const EDGE: Color32 = Color32::from_rgba_premultiplied(21, 21, 21, 21);
const TEXT: Color32 = Color32::from_rgb(241, 242, 244);
const SECONDARY: Color32 = Color32::from_rgb(197, 201, 208);
const MUTED: Color32 = Color32::from_rgb(148, 153, 163);
const HOVER: Color32 = Color32::from_rgba_premultiplied(13, 13, 13, 13);
const ACTIVE: Color32 = Color32::from_rgba_premultiplied(23, 23, 23, 23);

pub(super) fn style(ctx: &Context) {
    // Load the installed face at runtime. Other systems retain egui's built-in fonts.
    if let Some(root) = std::env::var_os("WINDIR") {
        let mut fonts = FontDefinitions::default();
        for (file, name, bold) in [
            ("segoeui.ttf", "ui", false),
            ("seguisb.ttf", "medium", true),
        ] {
            if let Ok(bytes) = fs::read(PathBuf::from(&root).join("Fonts").join(file)) {
                fonts
                    .font_data
                    .insert(name.into(), FontData::from_owned(bytes).into());
                let family = if bold {
                    FontFamily::Name("medium".into())
                } else {
                    FontFamily::Proportional
                };
                let mut faces = fonts.families[&FontFamily::Proportional].clone();
                faces.insert(0, name.into());
                fonts.families.insert(family, faces);
            }
        }
        ctx.set_fonts(fonts);
    }
    ctx.style_mut(|s| {
        s.visuals = Visuals::dark();
        s.visuals.panel_fill = DARK;
        s.visuals.window_fill = Color32::from_rgb(27, 28, 30);
        s.visuals.window_stroke = Stroke::new(1.0_f32, EDGE);
        s.visuals.window_corner_radius = CornerRadius::same(10);
        s.visuals.menu_corner_radius = CornerRadius::same(8);
        s.visuals.extreme_bg_color = Color32::from_rgb(37, 38, 41);
        s.visuals.selection.bg_fill = Color32::from_rgb(59, 63, 100);
        s.visuals.selection.stroke = Stroke::new(1.0_f32, TEXT);
        s.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, EDGE);
        s.visuals.widgets.noninteractive.fg_stroke.color = SECONDARY;
        let w = &mut s.visuals.widgets;
        for (state, bg, fg) in [
            (&mut w.inactive, Color32::from_rgb(40, 41, 44), SECONDARY),
            (&mut w.hovered, Color32::from_rgb(49, 50, 53), TEXT),
            (&mut w.active, Color32::from_rgb(57, 58, 62), TEXT),
            (&mut w.open, Color32::from_rgb(47, 48, 50), TEXT),
        ] {
            state.bg_fill = bg;
            state.weak_bg_fill = bg;
            state.fg_stroke.color = fg;
            state.bg_stroke = Stroke::NONE;
            state.corner_radius = CornerRadius::same(6);
            state.expansion = 0.;
        }
        s.spacing.button_padding = vec2(9., 4.);
        s.spacing.item_spacing = vec2(6., 6.);
        s.spacing.interact_size = vec2(32., 26.);
        s.spacing.menu_margin = Margin::same(5);
        for key in [TextStyle::Button, TextStyle::Body] {
            s.text_styles.insert(key, FontId::proportional(13.));
        }
    });
}

fn title(ui: &mut Ui, text: &str) {
    let family = FontFamily::Name("medium".into());
    let font = if ui.fonts(|f| f.families().contains(&family)) {
        FontId::new(13., family)
    } else {
        FontId::proportional(14.)
    };
    ui.label(RichText::new(text).font(font).color(TEXT));
}
#[derive(Clone, Copy)]
enum Icon {
    Logo,
    Line,
    Color,
    Select,
    Pan,
    Sidebar,
    Undo,
    Redo,
    Plus,
    Up,
    Down,
    Trash,
    Eye,
    Hidden,
    Layer,
    Grid,
    Fit,
    Fullscreen,
    ExitFullscreen,
    Minimize,
    Maximize,
    Restore,
    Close,
    File,
}
fn glyph(p: &Painter, c: Pos2, id: Icon, col: Color32) {
    let s = Stroke::new(1.4_f32, col);
    let at = |x, y| c + vec2(x, y);
    let path = |pts: &[(f32, f32)]| {
        p.add(eg::Shape::line(
            pts.iter().map(|&(x, y)| at(x, y)).collect(),
            s,
        ));
    };
    let frame = |w, h| Rect::from_center_size(c, vec2(w, h));
    match id {
        Icon::Logo => {
            for (x, y) in [(-8., -2.), (-2., -5.), (4., -7.)] {
                p.line_segment([at(x, 6.), at(x + 5., y)], Stroke::new(2.6_f32, col));
            }
        }
        Icon::Line => {
            path(&[(-5., 5.), (5., -5.)]);
            for i in [-6., 6.] {
                p.circle_stroke(at(i, -i), 2., s);
            }
        }
        Icon::Color => {
            p.circle_stroke(c, 8., s);
            p.circle_filled(at(2., 2.), 4.3, col);
        }
        Icon::Select => {
            let r = frame(15., 14.);
            p.extend(eg::Shape::dashed_line(
                &[r.min, r.right_top(), r.max, r.left_bottom(), r.min],
                s,
                2.7,
                2.1,
            ));
        }
        Icon::Pan => {
            for v in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y] {
                let end = c + v * 8.;
                p.line_segment([c, end], s);
                for i in [-1., 1.] {
                    p.line_segment([end, end - v * 2.7 + v.rot90() * 2.7 * i], s);
                }
            }
        }
        Icon::Sidebar => {
            p.rect_stroke(frame(16., 14.), 3., s, StrokeKind::Middle);
            path(&[(-2., -7.), (-2., 7.)]);
        }
        Icon::Undo | Icon::Redo => {
            let d = if matches!(id, Icon::Undo) { 1. } else { -1. };
            path(&[(-3. * d, -7.), (-7. * d, -3.), (-3. * d, 1.)]);
            path(&[
                (-7. * d, -3.),
                (2. * d, -3.),
                (5. * d, -2.),
                (7. * d, 1.),
                (7. * d, 5.),
            ]);
        }
        Icon::Plus => {
            path(&[(-5., 0.), (5., 0.)]);
            path(&[(0., -5.), (0., 5.)]);
        }
        Icon::Up | Icon::Down => {
            let d = if matches!(id, Icon::Up) { 1. } else { -1. };
            path(&[(-4., 2. * d), (0., -2. * d), (4., 2. * d)]);
        }
        Icon::Trash => {
            path(&[(-5., -3.), (-4., 6.), (4., 6.), (5., -3.)]);
            path(&[(-6., -4.), (6., -4.)]);
            path(&[(-2., -6.), (2., -6.)]);
        }
        Icon::Eye | Icon::Hidden => {
            path(&[
                (-8., 0.),
                (-5., -3.),
                (-2., -4.5),
                (2., -4.5),
                (5., -3.),
                (8., 0.),
                (5., 3.),
                (2., 4.5),
                (-2., 4.5),
                (-5., 3.),
                (-8., 0.),
            ]);
            p.circle_stroke(c, 2., s);
            if matches!(id, Icon::Hidden) {
                path(&[(-7., -7.), (7., 7.)]);
            }
        }
        Icon::Layer => {
            path(&[(-7., -2.), (0., -6.), (7., -2.), (0., 2.), (-7., -2.)]);
            path(&[(-7., 2.), (0., 6.), (7., 2.)]);
        }
        Icon::Grid => {
            p.rect_stroke(frame(14., 14.), 2., s, StrokeKind::Middle);
            for d in [-3.5, 3.5] {
                p.rect_filled(Rect::from_center_size(at(d, d), Vec2::splat(7.)), 1., col);
            }
        }
        Icon::Fit => {
            p.rect_stroke(frame(16., 13.), 2., s, StrokeKind::Middle);
            for d in [-1., 1.] {
                path(&[(4.5 * d, -2.5), (2. * d, 0.), (4.5 * d, 2.5)]);
            }
        }
        Icon::Fullscreen | Icon::ExitFullscreen => {
            for x in [-1., 1.] {
                for y in [-1., 1.] {
                    let corner = if matches!(id, Icon::Fullscreen) {
                        (7., 6.)
                    } else {
                        (3., 2.)
                    };
                    path(&[
                        (x * 3., y * 6.),
                        (x * corner.0, y * corner.1),
                        (x * 7., y * 2.),
                    ]);
                }
            }
        }
        Icon::Minimize => path(&[(-5., 0.), (5., 0.)]),
        Icon::Maximize => {
            p.rect_stroke(frame(10., 10.), 1., s, StrokeKind::Middle);
        }
        Icon::Restore => {
            path(&[(-3., -3.), (-3., -6.), (6., -6.), (6., 3.), (3., 3.)]);
            p.rect_stroke(
                Rect::from_min_max(at(-6., -3.), at(3., 6.)),
                1.,
                s,
                StrokeKind::Middle,
            );
        }
        Icon::Close => {
            path(&[(-5., -5.), (5., 5.)]);
            path(&[(-5., 5.), (5., -5.)]);
        }
        Icon::File => {
            path(&[
                (-5., -7.),
                (1., -7.),
                (5., -3.),
                (5., 7.),
                (-5., 7.),
                (-5., -7.),
            ]);
            path(&[(1., -7.), (1., -3.), (5., -3.)]);
        }
    }
}

fn icon(ui: &mut Ui, id: Icon, label: &str, size: f32, selected: bool, enabled: bool) -> bool {
    let (r, response) = ui.allocate_exact_size(
        Vec2::splat(size),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let hover = enabled && response.hovered();
    let bg = if hover && matches!(id, Icon::Close) {
        Color32::from_rgb(195, 43, 52)
    } else if selected {
        ACTIVE
    } else if hover {
        HOVER
    } else {
        Color32::TRANSPARENT
    };
    let col = if !enabled {
        Color32::from_gray(68)
    } else if hover || selected {
        TEXT
    } else {
        MUTED
    };
    ui.painter()
        .rect_filled(r, if size > 28. { 8. } else { 5. }, bg);
    glyph(ui.painter(), r.center(), id, col);
    let hit = response.clicked();
    response.on_hover_text(label);
    enabled && hit
}
fn action(ui: &mut Ui, label: &str, tip: &str) -> bool {
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_owned(), FontId::proportional(13.), SECONDARY);
    let (r, res) = ui.allocate_exact_size(vec2(galley.size().x + 18., 27.), Sense::click());
    if res.hovered() {
        ui.painter().rect_filled(r, 6., HOVER);
    }
    ui.painter()
        .galley(r.center() - galley.size() * 0.5, galley, SECONDARY);
    res.on_hover_text(tip).clicked()
}

// Leave resize gestures to the OS so constraints and display scaling stay native.
fn resize_window(ctx: &Context) {
    use eg::viewport::ResizeDirection::*;
    let Some((pos, pressed)) = ctx.input(|i| {
        let window = i.viewport();
        if window.maximized == Some(true) || window.fullscreen == Some(true) {
            return None;
        }
        Some((i.pointer.hover_pos()?, i.pointer.primary_pressed()))
    }) else {
        return;
    };
    let rect = ctx.screen_rect();
    let edge = |a: f32, b: f32| {
        if a < 5. {
            -1
        } else if b < 5. {
            1
        } else {
            0
        }
    };
    let x = edge(pos.x - rect.left(), rect.right() - pos.x);
    let y = edge(pos.y - rect.top(), rect.bottom() - pos.y);
    let (direction, cursor) = match (x, y) {
        (-1, -1) => (NorthWest, CursorIcon::ResizeNwSe),
        (1, 1) => (SouthEast, CursorIcon::ResizeNwSe),
        (-1, 1) => (SouthWest, CursorIcon::ResizeNeSw),
        (1, -1) => (NorthEast, CursorIcon::ResizeNeSw),
        (-1, 0) => (West, CursorIcon::ResizeHorizontal),
        (1, 0) => (East, CursorIcon::ResizeHorizontal),
        (0, -1) => (North, CursorIcon::ResizeVertical),
        (0, 1) => (South, CursorIcon::ResizeVertical),
        _ => return,
    };
    ctx.set_cursor_icon(cursor);
    if pressed {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
    }
}

pub(super) fn exit_rect(view: Rect) -> Rect {
    Rect::from_center_size(view.right_bottom() - vec2(30., 30.), Vec2::splat(34.))
}

impl Studio {
    fn tools(&mut self, ui: &mut Ui) {
        ui.add_space(12.);
        let (r, _) = ui.allocate_exact_size(Vec2::splat(32.), Sense::hover());
        glyph(ui.painter(), r.center(), Icon::Logo, TEXT);
        ui.add_space(12.);
        for (tool, id, label) in [
            (
                Tool::Line,
                Icon::Line,
                "Line    L\nLeft to draw, right to erase. Hold Shift to snap.",
            ),
            (
                Tool::Color,
                Icon::Color,
                "Color    C\nClick inside an outline or drag a lasso.",
            ),
            (
                Tool::Select,
                Icon::Select,
                "Select    S\nMove a selection or drag its corner to resize.",
            ),
            (
                Tool::Hand,
                Icon::Pan,
                "Pan    H\nHold Space to pan with any tool.",
            ),
        ] {
            if icon(ui, id, label, 32., self.tool == tool, true) {
                self.choose(tool);
            }
        }
        ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
            ui.add_space(12.);
            if icon(
                ui,
                Icon::Sidebar,
                "Toggle sidebar    Ctrl+B",
                32.,
                self.collapsed,
                true,
            ) {
                self.collapsed = !self.collapsed;
                ui.ctx().request_repaint();
            }
        });
    }

    fn top(&mut self, ui: &mut Ui) {
        let (full, maximized) = ui.input(|i| {
            (
                i.viewport().fullscreen.unwrap_or(false),
                i.viewport().maximized.unwrap_or(false),
            )
        });
        if !full {
            let drag = ui.interact(
                ui.max_rect(),
                ui.id().with("window-drag"),
                Sense::click_and_drag(),
            );
            if drag.double_clicked() {
                ui.ctx()
                    .send_viewport_cmd(ViewportCommand::Maximized(!maximized));
            } else if drag.drag_started_by(PointerButton::Primary) {
                ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
            }
        }
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 3.;
            let (r, _) = ui.allocate_exact_size(vec2(22., 20.), Sense::hover());
            glyph(ui.painter(), r.center(), Icon::File, MUTED);
            let name = self
                .path
                .as_ref()
                .and_then(|p| p.file_stem())
                .and_then(|v| v.to_str())
                .unwrap_or("Untitled");
            let width = (ui.available_width() - if full { 372. } else { 489. }).clamp(64., 270.);
            ui.scope_builder(
                UiBuilder::new().max_rect(Rect::from_min_size(
                    ui.available_rect_before_wrap().min,
                    vec2(width, ui.available_height()),
                )),
                |ui| {
                    ui.add(Label::new(RichText::new(name).color(TEXT)).truncate())
                        .on_hover_text(name);
                },
            );
            if self.dirty {
                let (r, res) = ui.allocate_exact_size(Vec2::splat(10.), Sense::hover());
                ui.painter().circle_filled(r.center(), 3., MUTED);
                res.on_hover_text("Unsaved changes");
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !full {
                    if icon(ui, Icon::Close, "Close    Alt+F4", 30., false, true) && self.confirm()
                    {
                        self.exit = true;
                        ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                    }
                    let (id, tip) = if maximized {
                        (Icon::Restore, "Restore")
                    } else {
                        (Icon::Maximize, "Maximize")
                    };
                    if icon(ui, id, tip, 30., false, true) {
                        ui.ctx()
                            .send_viewport_cmd(ViewportCommand::Maximized(!maximized));
                    }
                    if icon(ui, Icon::Minimize, "Minimize", 30., false, true) {
                        ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
                    }
                    ui.add_space(5.);
                    ui.add(Separator::default().vertical().shrink(14.));
                    ui.add_space(7.);
                }
                ui.menu_button(RichText::new("Export").color(TEXT), |ui| {
                    for (label, ext) in [("PNG image", "png"), ("SVG vector", "svg")] {
                        if ui.button(label).clicked() {
                            ui.close_menu();
                            self.save(ext, true);
                        }
                    }
                });
                ui.add_space(6.);
                if action(
                    ui,
                    "Save",
                    "Save project    Ctrl+S\nSave as    Ctrl+Shift+S",
                ) {
                    self.save("weistos", false)
                }
                if action(ui, "Open", "Open project    Ctrl+O") {
                    self.open()
                }
                if action(ui, "New", "New canvas    Ctrl+N") {
                    self.dimensions = Some((CanvasDialog::New, self.art.size))
                }
                ui.add_space(7.);
                ui.add(Separator::default().vertical().shrink(14.));
                ui.add_space(7.);
                if icon(
                    ui,
                    Icon::Redo,
                    "Redo    Ctrl+Y",
                    28.,
                    false,
                    !self.redo.is_empty(),
                ) {
                    self.history(true)
                }
                if icon(
                    ui,
                    Icon::Undo,
                    "Undo    Ctrl+Z",
                    28.,
                    false,
                    !self.undo.is_empty(),
                ) {
                    self.history(false)
                }
            });
        });
    }

    fn colors(&mut self, ui: &mut Ui) {
        if !ui.input(|i| i.pointer.any_down()) {
            self.editing_background = false;
        }
        let mut bg = self.art.background;
        for (name, rgb) in [("Ink", &mut self.rgb), ("Background", &mut bg)] {
            ui.horizontal(|ui| {
                ui.spacing_mut().interact_size = vec2(24., 24.);
                ui.spacing_mut().item_spacing.x = 10.;
                ui.color_edit_button_srgb(rgb);
                ui.label(name);
                let [r, g, b] = *rgb;
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("#{r:02X}{g:02X}{b:02X}"))
                            .monospace()
                            .size(12.)
                            .color(MUTED),
                    );
                });
            });
        }
        if bg != self.art.background {
            self.background(bg)
        }
        ui.add_space(6.);
        for row in [
            [0x191c25, 0x535868, 0x97a1b3, 0xd3d9e2, 0xf4eee2, 0xffffff],
            [0xe8435c, 0xfa8953, 0xffcf65, 0x63d099, 0x39baca, 0x487bf0],
            [0x823750, 0xac6445, 0xffba98, 0x237966, 0x8255df, 0xf485b9],
        ] {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = (ui.available_width() - 144.) / 5.;
                for hex in row {
                    let [_, r, g, b] = i32::to_be_bytes(hex);
                    let (area, res) = ui.allocate_exact_size(Vec2::splat(24.), Sense::click());
                    let c = area.center();
                    ui.painter()
                        .circle_filled(c, 10., Color32::from_rgb(r, g, b));
                    ui.painter().circle_stroke(
                        c,
                        10.,
                        Stroke::new(1.0_f32, Color32::from_white_alpha(34)),
                    );
                    if self.rgb == [r, g, b] || res.hovered() {
                        ui.painter().circle_stroke(
                            c,
                            12.5,
                            Stroke::new(1.2_f32, if res.hovered() { SECONDARY } else { TEXT }),
                        );
                    }
                    if res.clicked() {
                        self.rgb = [r, g, b]
                    }
                    if res.secondary_clicked() {
                        self.background([r, g, b])
                    }
                    res.on_hover_text("Left click for ink, right click for background");
                }
            });
        }
    }

    fn weight(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            title(ui, "Line weight");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add(
                    DragValue::new(&mut self.width)
                        .range(0.25..=512.)
                        .speed(0.25)
                        .suffix(" px")
                        .max_decimals(2),
                );
            });
        });
        let (r, res) =
            ui.allocate_exact_size(vec2(ui.available_width(), 18.), Sense::click_and_drag());
        let rail = r.shrink2(vec2(6., 0.));
        if let Some(p) = res.interact_pointer_pos() {
            let t = ((p.x - rail.left()) / rail.width()).clamp(0., 1.);
            self.width = (2_f64.powf(t as f64 * 11.)).round() * 0.25;
        }
        let y = r.center().y;
        let x = rail.left() + rail.width() * ((self.width * 4.).log2() / 11.) as f32;
        let p = ui.painter();
        p.line_segment(
            [pos2(rail.left(), y), pos2(rail.right(), y)],
            Stroke::new(3.0_f32, ACTIVE),
        );
        p.line_segment(
            [pos2(rail.left(), y), pos2(x, y)],
            Stroke::new(3.0_f32, SECONDARY),
        );
        p.circle_filled(pos2(x, y), if res.hovered() { 6. } else { 5. }, TEXT);
        res.on_hover_text("Alt + wheel over the canvas");
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 4. * ui.spacing().item_spacing.x) / 5.;
            for n in [1, 3, 6, 12, 24] {
                let (r, res) = ui.allocate_exact_size(vec2(w, 27.), Sense::click());
                let selected = self.width == n as f64;
                let p = ui.painter();
                p.rect_filled(
                    r,
                    5.,
                    if selected || res.hovered() {
                        ACTIVE
                    } else {
                        HOVER
                    },
                );
                p.circle_filled(
                    r.center(),
                    (n as f32).sqrt() * 1.55,
                    if selected { TEXT } else { SECONDARY },
                );
                if res.clicked() {
                    self.width = n as f64
                }
                res.on_hover_text(format!("{n} px"));
            }
        });
    }

    fn layers(&mut self, ui: &mut Ui) {
        let i = self.art.active;
        let count = self.art.layers.len();
        ui.horizontal(|ui| {
            title(ui, "Layers");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 0.;
                if icon(ui, Icon::Plus, "Add layer", 24., false, true) {
                    self.cancel();
                    self.checkpoint();
                    let mut n = count + 1;
                    while self
                        .art
                        .layers
                        .iter()
                        .any(|l| l.name == format!("Layer {n}"))
                    {
                        n += 1;
                    }
                    self.art.layers.insert(i + 1, Layer::new(n));
                    self.art.active = i + 1;
                }
                if icon(ui, Icon::Trash, "Delete layer", 24., false, count > 1) {
                    self.cancel();
                    self.checkpoint();
                    self.art.layers.remove(i);
                    self.art.active = i.min(count - 2);
                }
                for (id, name, j) in [
                    (Icon::Down, "Move down", i.checked_sub(1)),
                    (Icon::Up, "Move up", (i + 1 < count).then_some(i + 1)),
                ] {
                    if icon(ui, id, name, 24., false, j.is_some())
                        && let Some(j) = j
                    {
                        self.cancel();
                        self.checkpoint();
                        self.art.layers.swap(i, j);
                        self.art.active = j;
                    }
                }
            });
        });
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.;
                for j in (0..self.art.layers.len()).rev() {
                    let layer = &self.art.layers[j];
                    let visible = layer.visible;
                    let active = j == self.art.active;
                    let (r, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 32.), Sense::hover());
                    let eye = Rect::from_min_size(r.right_top() - vec2(32., 0.), Vec2::splat(32.));
                    let row = ui.interact(
                        Rect::from_min_max(r.min, eye.left_bottom()),
                        ui.id().with(("layer", j)),
                        Sense::click(),
                    );
                    let toggle = ui.interact(eye, ui.id().with(("eye", j)), Sense::click());
                    let p = ui.painter();
                    if active || row.hovered() {
                        p.rect_filled(r, 6., if active { ACTIVE } else { HOVER });
                    }
                    let color = if !visible {
                        MUTED
                    } else if active {
                        TEXT
                    } else {
                        SECONDARY
                    };
                    glyph(p, r.left_center() + vec2(17., 0.), Icon::Layer, color);
                    glyph(
                        p,
                        eye.center(),
                        if visible { Icon::Eye } else { Icon::Hidden },
                        if toggle.hovered() { TEXT } else { MUTED },
                    );
                    p.with_clip_rect(row.rect).text(
                        r.left_center() + vec2(34., 0.),
                        Align2::LEFT_CENTER,
                        &layer.name,
                        FontId::proportional(13.),
                        color,
                    );
                    if row.clicked() {
                        self.cancel();
                        self.art.active = j
                    }
                    if toggle.clicked() {
                        self.cancel();
                        self.checkpoint();
                        self.art.layers[j].visible = !visible;
                    }
                    toggle.on_hover_text(if visible { "Hide layer" } else { "Show layer" });
                }
            });
    }
    fn panel(&mut self, ui: &mut Ui) {
        ui.add_space(10.);
        ui.horizontal(|ui| {
            let (tool, key) = match self.tool {
                Tool::Line => ("Line", "L"),
                Tool::Color => ("Color", "C"),
                Tool::Select => ("Select", "S"),
                Tool::Hand => ("Pan", "H"),
            };
            title(ui, tool);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (r, _) = ui.allocate_exact_size(vec2(19., 19.), Sense::hover());
                ui.painter()
                    .rect_stroke(r, 4., Stroke::new(1.0_f32, ACTIVE), StrokeKind::Inside);
                ui.painter().text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    key,
                    FontId::proportional(11.),
                    MUTED,
                );
            });
        });
        ui.add_space(8.);
        self.colors(ui);
        ui.add_space(9.);
        ui.separator();
        ui.add_space(6.);
        self.weight(ui);
        ui.add_space(9.);
        ui.separator();
        ui.add_space(6.);
        self.layers(ui);
    }

    fn status(&mut self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            let [w, h] = self.art.size;
            if action(ui, &format!("{w} \u{00d7} {h}"), "Resize canvas    Ctrl+E") {
                self.dimensions = Some((CanvasDialog::Resize, self.art.size));
            }
            if icon(ui, Icon::Fit, "Fit canvas    Ctrl+0", 26., false, true) {
                self.fit = true
            }
            if icon(ui, Icon::Grid, "Checkerboard", 26., self.grid, true) {
                self.grid = !self.grid;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon(ui, Icon::Fullscreen, "Fullscreen    F11", 26., false, true) {
                    self.toggle_fullscreen(ui.ctx());
                }
                if action(ui, &format!("{:.0}%", self.zoom * 100.), "Reset to 100%") {
                    self.pan = Vec2::ZERO;
                    self.zoom = 1.;
                    self.fit = false
                }
                ui.add_space(12.);
                let hint = match self.tool {
                    Tool::Line => "Left to draw    /    Right to erase",
                    Tool::Color => "Start inside a closed outline",
                    Tool::Select => "Drag a box to select",
                    Tool::Hand => "Drag to pan",
                };
                if self.message.is_empty() {
                    ui.add(Label::new(RichText::new(hint).size(12.).color(MUTED)).truncate());
                } else if ui
                    .add(
                        Label::new(RichText::new(&self.message).color(TEXT))
                            .truncate()
                            .sense(Sense::click()),
                    )
                    .on_hover_text(&self.message)
                    .clicked()
                {
                    self.message.clear()
                }
            });
        });
    }

    pub(super) fn workspace(&mut self, ctx: &Context) {
        if self.windowed.is_some() {
            CentralPanel::default()
                .frame(eg::Frame::new().fill(DARK))
                .show(ctx, |ui| {
                    let button = exit_rect(ui.max_rect());
                    self.canvas(ui);
                    let response =
                        ui.interact(button, ui.id().with("exit-fullscreen"), Sense::click());
                    let alpha = if response.hovered() { 230 } else { 150 };
                    ui.painter()
                        .rect_filled(button, 8., Color32::from_black_alpha(alpha));
                    ui.painter().rect_stroke(
                        button,
                        8.,
                        Stroke::new(1.0_f32, ACTIVE),
                        StrokeKind::Inside,
                    );
                    glyph(ui.painter(), button.center(), Icon::ExitFullscreen, TEXT);
                    if response.clicked() {
                        self.toggle_fullscreen(ctx);
                    }
                });
            return;
        }
        if self.dimensions.is_none() && self.drag.is_none() {
            resize_window(ctx);
        }
        let width = if self.collapsed { 48. } else { 280. };
        SidePanel::left("sidebar")
            .exact_width(width)
            .resizable(false)
            .show_separator_line(false)
            .frame(eg::Frame::new().fill(DARK))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let rail = Rect::from_min_size(rect.min, vec2(48., rect.height()));
                ui.scope_builder(
                    UiBuilder::new().max_rect(rail.shrink2(vec2(8., 0.))),
                    |ui| self.tools(ui),
                );
                if width > 48. {
                    ui.painter().vline(
                        rail.right(),
                        rect.y_range(),
                        Stroke::new(1.0_f32, Color32::from_white_alpha(14)),
                    );
                    let controls =
                        Rect::from_min_max(rail.right_top(), rect.max).shrink2(vec2(18., 8.));
                    ui.scope_builder(UiBuilder::new().max_rect(controls), |ui| self.panel(ui));
                }
            });
        CentralPanel::default()
            .frame(eg::Frame::new().fill(DARK).inner_margin(Margin {
                left: 0,
                right: 8,
                top: 8,
                bottom: 8,
            }))
            .show(ctx, |ui| {
                let r = ui.max_rect();
                let content = r.shrink2(vec2(1., 0.));
                let view =
                    Rect::from_min_max(content.min + vec2(0., 46.), content.max - vec2(0., 38.));
                let p = ui.painter();
                p.rect_filled(r, 12., PANEL);
                p.rect_stroke(r, 12., Stroke::new(1.0_f32, EDGE), StrokeKind::Inside);
                p.hline(view.x_range(), view.top(), Stroke::new(1.0_f32, EDGE));
                p.hline(view.x_range(), view.bottom(), Stroke::new(1.0_f32, EDGE));
                let header =
                    Rect::from_min_max(content.min, view.right_top()).shrink2(vec2(14., 0.));
                let footer =
                    Rect::from_min_max(view.left_bottom(), content.max).shrink2(vec2(10., 0.));
                ui.scope_builder(UiBuilder::new().max_rect(header), |ui| self.top(ui));
                ui.scope_builder(UiBuilder::new().max_rect(footer), |ui| self.status(ui));
                ui.scope_builder(UiBuilder::new().max_rect(view), |ui| {
                    ui.set_clip_rect(view.shrink(1.));
                    self.canvas(ui);
                });
            });
    }
}
