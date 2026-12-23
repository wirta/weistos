#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod art;
use art::*;
use eframe::egui::{self as eg, *};
use std::{fs, path::PathBuf};

const MINT: Color32 = Color32::from_rgb(112, 229, 190);
const PANEL: Color32 = Color32::from_rgb(32, 35, 42);
const DIM: Color32 = Color32::from_rgb(160, 170, 186);
const DARK: Color32 = Color32::from_rgb(20, 22, 27);

fn main() -> eframe::Result {
    let mut icon = Art::new([64, 64]);
    icon.layer()
        .paint(rect([0., 0.], [64., 64.]), Some([32, 35, 42]), false);
    for (x, y) in [(9., 24.), (25., 16.), (41., 10.)] {
        icon.layer().paint(
            line([x, 51.], [x + 14., y], 8.),
            Some([112, 229, 190]),
            true,
        );
    }
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_icon(IconData {
                rgba: icon.raster([64, 64], 1., [0., 0.]).take(),
                width: 64,
                height: 64,
            })
            .with_inner_size([1280., 840.])
            .with_min_inner_size([860., 600.]),
        ..Default::default()
    };
    eframe::run_native(
        "Weistos",
        options,
        Box::new(|cc| {
            cc.egui_ctx.style_mut(|s| {
                s.visuals = Visuals::dark();
                s.visuals.panel_fill = PANEL;
                s.visuals.selection.bg_fill = Color32::from_rgb(40, 84, 76);
                s.visuals.widgets.inactive.bg_fill = Color32::from_rgb(49, 54, 64);
                s.spacing.button_padding = vec2(10., 7.);
                s.spacing.item_spacing = vec2(6., 7.);
                s.spacing.interact_size.y = 26.;
            });
            cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
            Ok(Box::new(Studio::new()))
        }),
    )
}

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Line,
    Color,
    Select,
    Hand,
}
enum Action {
    Line,
    Color(Shapes, Vec<Point>),
    Box,
    Move(Rect, bool),
    Pan(Vec2),
}
struct Drag {
    action: Action,
    start: Pos2,
    end: Pos2,
    right: bool,
}
fn pt(p: Pos2) -> Point {
    [p.x as f64, p.y as f64]
}
fn region(r: Rect) -> Shapes {
    rect(pt(r.min), pt(r.max))
}
fn moved(r: Rect, resize: bool, d: Vec2) -> Rect {
    if resize {
        Rect::from_min_max(r.min, (r.max + d).max(r.min + Vec2::splat(1.)))
    } else {
        r.translate(d)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum CanvasDialog {
    New,
    Resize,
}
struct Studio {
    art: Art,
    undo: Vec<Art>,
    redo: Vec<Art>,
    path: Option<PathBuf>,
    dirty: bool,
    tool: Tool,
    rgb: Rgb,
    width: f64,
    zoom: f32,
    pan: Vec2,
    fit: bool,
    grid: bool,
    drag: Option<Drag>,
    selection: Option<Rect>,
    clipboard: Option<(Rect, Vec<Mark>)>,
    texture: Option<TextureHandle>,
    view: Option<(Rect, Rect, f32)>,
    message: String,
    dimensions: Option<(CanvasDialog, [u32; 2])>,
    editing_background: bool,
    exit: bool,
}
impl Studio {
    fn new() -> Self {
        Self {
            art: Art::new([1600, 1200]),
            undo: vec![],
            redo: vec![],
            path: None,
            dirty: false,
            tool: Tool::Line,
            rgb: [25, 28, 37],
            width: 8.,
            zoom: 1.,
            pan: Vec2::ZERO,
            fit: true,
            grid: false,
            drag: None,
            selection: None,
            clipboard: None,
            texture: None,
            view: None,
            message: String::new(),
            dimensions: None,
            editing_background: false,
            exit: false,
        }
    }
    fn cancel(&mut self) {
        self.drag = None;
        self.selection = None;
        self.view = None;
    }
    fn checkpoint(&mut self) {
        if self.undo.len() >= 100 {
            self.undo.remove(0);
        }
        self.undo.push(self.art.clone());
        self.redo.clear();
        self.dirty = true;
        self.view = None;
    }
    fn resize(&mut self, size: [u32; 2]) {
        if self.art.size == size {
            return;
        }
        self.cancel();
        self.checkpoint();
        self.art.size = size;
        self.fit = true;
    }
    fn background(&mut self, rgb: Rgb) {
        self.grid = false;
        if rgb == self.art.background {
            return;
        }
        if !self.editing_background {
            self.checkpoint();
        }
        self.editing_background = true;
        self.art.background = rgb;
    }
    fn history(&mut self, forward: bool) {
        self.cancel();
        let (from, to) = if forward {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(a) = from.pop() {
            if a.size != self.art.size {
                self.fit = true;
            }
            to.push(std::mem::replace(&mut self.art, a));
            self.dirty = true;
        }
    }
    fn confirm(&self) -> bool {
        !self.dirty
            || rfd::MessageDialog::new()
                .set_title("Weistos")
                .set_description("Discard unsaved changes?")
                .set_buttons(rfd::MessageButtons::YesNo)
                .show()
                == rfd::MessageDialogResult::Yes
    }
    fn reset(&mut self, a: Art, path: Option<PathBuf>) {
        self.art = a;
        self.path = path;
        self.dirty = false;
        self.undo.clear();
        self.redo.clear();
        self.cancel();
        self.fit = true;
        self.message.clear();
    }
    fn open(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("Weistos", &["weistos"])
            .pick_file()
        {
            match fs::read(&p)
                .ok()
                .and_then(|b| serde_json::from_slice::<Art>(&b).ok())
                .filter(Art::valid)
            {
                Some(a) => {
                    if self.confirm() {
                        self.reset(a, Some(p))
                    }
                }
                None => self.message = "Cannot read this Weistos project".into(),
            }
        }
    }
    fn save(&mut self, ext: &str, as_new: bool) {
        let project = ext == "weistos";
        let stem = self
            .path
            .as_ref()
            .and_then(|p| p.file_stem())
            .and_then(|s| s.to_str())
            .unwrap_or("Untitled");
        let Some(p) = (if project && !as_new {
            self.path.clone()
        } else {
            None
        })
        .or_else(|| {
            rfd::FileDialog::new()
                .add_filter(ext, &[ext])
                .set_file_name(format!("{stem}.{ext}"))
                .save_file()
        }) else {
            return;
        };
        let result = match ext {
            "svg" => fs::write(&p, self.art.svg()).map_err(|e| e.to_string()),
            "png" => self
                .art
                .raster(self.art.size, 1., [0., 0.])
                .save_png(&p)
                .map_err(|e| e.to_string()),
            _ => serde_json::to_vec(&self.art)
                .map_err(|e| e.to_string())
                .and_then(|data| fs::write(&p, data).map_err(|e| e.to_string())),
        };
        match result {
            Ok(()) => {
                self.message = format!("Saved {}", p.display());
                if project {
                    self.path = Some(p);
                    self.dirty = false
                }
            }
            Err(e) => self.message = format!("Save failed: {e}"),
        }
    }
    fn choose(&mut self, t: Tool) {
        if t != self.tool {
            self.cancel();
            self.tool = t;
            self.message.clear()
        }
    }
    fn copy(&mut self, ctx: &Context, cut: bool) {
        if let Some(r) = self.selection {
            let marks = self.art.layer().copy(&region(r));
            if !marks.is_empty() {
                let mut clip = Art::new(self.art.size);
                clip.layer().marks = marks.clone();
                ctx.copy_text(clip.svg());
                self.clipboard = Some((r, marks));
                if cut {
                    self.delete()
                }
            }
        }
    }
    fn delete(&mut self) {
        if let Some(r) = self.selection
            && self.art.layer().visible
        {
            self.checkpoint();
            self.art.layer().paint(region(r), None, false);
            self.selection = None;
        }
    }
    fn paste(&mut self) {
        if let Some((r, mut marks)) = self.clipboard.clone()
            && self.art.layer().visible
        {
            self.choose(Tool::Select);
            self.checkpoint();
            let d = if r.min.x >= self.art.size[0] as f32 || r.min.y >= self.art.size[1] as f32 {
                -r.min.to_vec2()
            } else {
                Vec2::splat(12.)
            };
            transform(&mut marks, [d.x as f64, d.y as f64], [1., 1.]);
            self.art.layer().marks.extend(marks);
            self.selection = Some(r.translate(d));
        }
    }
    fn keys(&mut self, ctx: &Context) {
        if ctx.wants_keyboard_input() || self.dimensions.is_some() {
            return;
        }
        let key = |k| ctx.input(|i| i.key_pressed(k));
        if key(Key::Escape) {
            self.cancel();
            self.message.clear()
        }
        if self.drag.is_some() {
            return;
        }
        let m = ctx.input(|i| i.modifiers);
        if m.command {
            if key(Key::Z) {
                self.history(m.shift)
            }
            if key(Key::Y) {
                self.history(true)
            }
            if key(Key::O) {
                self.open()
            }
            if key(Key::S) {
                self.save("weistos", m.shift)
            }
            if key(Key::N) {
                self.dimensions = Some((CanvasDialog::New, self.art.size))
            }
            if key(Key::E) {
                self.dimensions = Some((CanvasDialog::Resize, self.art.size))
            }
            if key(Key::A) {
                self.choose(Tool::Select);
                self.selection = Some(Rect::from_min_size(Pos2::ZERO, self.size()))
            }
            if key(Key::D) {
                self.cancel()
            }
            if key(Key::Num0) {
                self.fit = true
            }
        } else {
            for (k, t) in [
                (Key::L, Tool::Line),
                (Key::C, Tool::Color),
                (Key::S, Tool::Select),
                (Key::H, Tool::Hand),
            ] {
                if key(k) {
                    self.choose(t)
                }
            }
            if key(Key::Delete) || key(Key::Backspace) {
                self.delete()
            }
        }
        ctx.input(|i| {
            for e in &i.events {
                match e {
                    Event::Copy => self.copy(ctx, false),
                    Event::Cut => self.copy(ctx, true),
                    Event::Paste(_) => self.paste(),
                    _ => {}
                }
            }
        });
        // Winit may omit Paste when the system clipboard has no text.
        if m.command
            && key(Key::V)
            && !ctx.input(|i| i.events.iter().any(|e| matches!(e, Event::Paste(_))))
        {
            self.paste()
        }
    }
    fn size(&self) -> Vec2 {
        vec2(self.art.size[0] as f32, self.art.size[1] as f32)
    }
    fn apply(&self, a: &mut Art, d: &Drag) {
        let layer = a.layer();
        let color = (!d.right).then_some(self.rgb);
        match &d.action {
            Action::Line => layer.paint(line(pt(d.start), pt(d.end), self.width), color, true),
            Action::Color(area, path) => layer.paint(shade(area, path), color, false),
            Action::Move(r, resize) => {
                let dst = moved(*r, *resize, d.end - d.start);
                let mut marks = layer.copy(&region(*r));
                layer.paint(region(*r), None, false);
                let scale = dst.size() / r.size();
                transform(
                    &mut marks,
                    pt(dst.min - r.min.to_vec2() * scale),
                    [scale.x as f64, scale.y as f64],
                );
                layer.marks.extend(marks);
            }
            _ => {}
        }
    }
    fn finish(&mut self) {
        let Some(d) = self.drag.take() else { return };
        self.view = None;
        match &d.action {
            Action::Box => {
                let r = Rect::from_two_pos(d.start, d.end);
                self.selection = (r.width() > 0.5 && r.height() > 0.5).then_some(r);
                return;
            }
            Action::Pan(_) => return,
            Action::Move(r, resize) => {
                if d.start == d.end {
                    return;
                }
                self.selection = Some(moved(*r, *resize, d.end - d.start));
            }
            _ => {}
        }
        let mut a = self.art.clone();
        self.apply(&mut a, &d);
        self.checkpoint();
        self.art = a;
    }

    fn pointer(&mut self, ui: &Ui, view: Rect, hover: bool) -> Rect {
        if self.fit {
            self.zoom = ((view.size() - Vec2::splat(72.)) / self.size())
                .min_elem()
                .clamp(0.01, 32.);
            self.pan = Vec2::ZERO;
            self.fit = false;
        }
        let ctx = ui.ctx();
        let pointer = ctx.pointer_hover_pos().unwrap_or(view.center());
        let events = ctx.input(|i| i.events.clone());
        if hover && self.drag.is_none() {
            for e in &events {
                if let Event::MouseWheel {
                    delta,
                    modifiers,
                    unit,
                    ..
                } = e
                {
                    let steps = match unit {
                        MouseWheelUnit::Point => delta.y / 40.,
                        _ => delta.y,
                    };
                    if modifiers.command {
                        let prev = self.zoom;
                        self.zoom = (prev * 1.16_f32.powf(steps)).clamp(0.01, 64.);
                        self.pan += (pointer - view.center() - self.pan) * (1. - self.zoom / prev);
                    } else if modifiers.alt {
                        self.width = (self.width
                            + steps as f64 * if self.width > 30. { 2. } else { 1. })
                        .clamp(0.25, 512.);
                    }
                }
            }
        }
        let page = Rect::from_center_size(view.center() + self.pan, self.size() * self.zoom);
        if self.dimensions.is_some() {
            return page;
        }
        for e in events {
            let (pos, press, release) = match e {
                Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    ..
                } => (pos, pressed.then_some(button), !pressed),
                Event::PointerMoved(pos) => (pos, None, false),
                Event::WindowFocused(false) => {
                    if self.drag.is_some() {
                        self.cancel()
                    }
                    continue;
                }
                _ => continue,
            };
            let p = ((pos - page.min) / self.zoom).to_pos2();
            if let Some(button) = press
                && hover
                && self.drag.is_none()
            {
                self.message.clear();
                let right = button == PointerButton::Secondary;
                let pan = button == PointerButton::Middle
                    || ctx.input(|i| i.key_down(Key::Space))
                    || self.tool == Tool::Hand;
                let action = if pan {
                    Action::Pan(self.pan)
                } else if !self.art.layer().visible {
                    self.message = "Show the active layer before editing".into();
                    continue;
                } else if self.tool == Tool::Select {
                    if right {
                        self.selection = None;
                        continue;
                    }
                    if let Some(r) = self.selection
                        && r.max.distance(p) * self.zoom <= 10.
                    {
                        Action::Move(r, true)
                    } else if let Some(r) = self.selection
                        && r.contains(p)
                    {
                        Action::Move(r, false)
                    } else {
                        self.selection = None;
                        Action::Box
                    }
                } else if !page.contains(pos) {
                    continue;
                } else if self.tool == Tool::Color {
                    if let Some(area) = self.art.enclosed(pt(p)) {
                        Action::Color(area, vec![pt(p)])
                    } else {
                        self.message =
                            "Start inside a closed outline. Check for gaps or hidden lines.".into();
                        continue;
                    }
                } else {
                    Action::Line
                };
                let start = if pan { pos } else { p };
                self.drag = Some(Drag {
                    action,
                    start,
                    end: start,
                    right,
                });
                self.view = None;
            }
            if let Some(d) = &mut self.drag {
                d.end = p;
                match &mut d.action {
                    Action::Pan(base) => {
                        self.pan = *base + (pos - d.start);
                        d.end = pos;
                    }
                    Action::Color(_, path) => {
                        let last = path.last().unwrap();
                        if (last[0] - p.x as f64).hypot(last[1] - p.y as f64) * self.zoom as f64
                            >= 1.5
                        {
                            path.push(pt(p))
                        }
                    }
                    Action::Line if ctx.input(|i| i.modifiers.shift) => {
                        let v = p - d.start;
                        let step = std::f32::consts::FRAC_PI_4;
                        d.end =
                            d.start + Vec2::angled((v.angle() / step).round() * step) * v.length();
                    }
                    _ => {}
                }
                self.view = None;
                if release {
                    self.finish()
                }
            }
        }
        Rect::from_center_size(view.center() + self.pan, self.size() * self.zoom)
    }

    fn canvas(&mut self, ui: &mut Ui) {
        let view = ui.max_rect();
        let resp = ui.allocate_rect(view, Sense::click_and_drag());
        let hover = resp.hovered();
        let page = self.pointer(ui, view, hover);
        let painter = ui.painter();
        let visible = page.intersect(view);
        if visible.is_positive() {
            painter.rect_filled(page.translate(vec2(0., 5.)).expand(2.), 1., Color32::BLACK);
            let [r, g, b] = self.art.background;
            painter.rect_filled(
                page,
                0.,
                if self.grid {
                    Color32::WHITE
                } else {
                    Color32::from_rgb(r, g, b)
                },
            );
            if self.grid {
                let checker = painter.with_clip_rect(visible);
                for i in 0..=(visible.width() / 12.) as i32 {
                    for j in 0..=(visible.height() / 12.) as i32 {
                        if (i + j) % 2 == 0 {
                            checker.rect_filled(
                                Rect::from_min_size(
                                    visible.min + vec2(i as f32, j as f32) * 12.,
                                    Vec2::splat(12.),
                                ),
                                0.,
                                Color32::from_gray(220),
                            );
                        }
                    }
                }
            }
            let dpi = ui
                .ctx()
                .pixels_per_point()
                .min(4096. / visible.size().max_elem());
            if self.view != Some((visible, page, dpi)) {
                let mut preview;
                let a = if let Some(d) = &self.drag
                    && !matches!(d.action, Action::Box | Action::Pan(_))
                {
                    preview = self.art.clone();
                    self.apply(&mut preview, d);
                    &preview
                } else {
                    &self.art
                };
                let dims = (visible.size() * dpi).ceil().max(Vec2::splat(1.));
                let pix = a.raster(
                    [dims.x as u32, dims.y as u32],
                    self.zoom * dpi,
                    ((page.min - visible.min) * dpi).into(),
                );
                let img = ColorImage::from_rgba_premultiplied(
                    [pix.width() as usize, pix.height() as usize],
                    pix.data(),
                );
                if let Some(t) = &mut self.texture {
                    t.set(img, TextureOptions::LINEAR)
                } else {
                    self.texture = Some(ui.ctx().load_texture("art", img, TextureOptions::LINEAR))
                }
                self.view = Some((visible, page, dpi));
            }
            if let Some(tex) = &self.texture {
                painter.with_clip_rect(visible).image(
                    tex.id(),
                    Rect::from_min_size(visible.min, tex.size_vec2() / dpi),
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                    Color32::WHITE,
                );
            }
        }
        let screen = |p: Pos2| page.min + p.to_vec2() * self.zoom;
        let mut selection = self.selection;
        if let Some(d) = &self.drag {
            match &d.action {
                Action::Box => selection = Some(Rect::from_two_pos(d.start, d.end)),
                Action::Move(r, resize) => selection = Some(moved(*r, *resize, d.end - d.start)),
                Action::Color(_, path) => {
                    let points = path
                        .iter()
                        .map(|p| screen(pos2(p[0] as f32, p[1] as f32)))
                        .collect();
                    painter.add(eg::Shape::closed_line(
                        points,
                        Stroke::new(1.5_f32, Color32::from_rgb(18, 166, 145)),
                    ));
                }
                _ => {}
            }
        }
        if let Some(r) = selection {
            let r = Rect::from_min_max(screen(r.min), screen(r.max));
            painter.rect_stroke(
                r,
                0.,
                Stroke::new(2.0_f32, Color32::BLACK),
                StrokeKind::Middle,
            );
            painter.extend(eg::Shape::dashed_line(
                &[r.min, r.right_top(), r.max, r.left_bottom(), r.min],
                Stroke::new(1.5_f32, MINT),
                5.,
                4.,
            ));
            painter.rect_filled(Rect::from_center_size(r.max, Vec2::splat(10.)), 2., MINT);
        }
        if hover {
            let hand = self.tool == Tool::Hand || ui.input(|i| i.key_down(Key::Space));
            ui.ctx().set_cursor_icon(if hand {
                CursorIcon::Grab
            } else {
                CursorIcon::Crosshair
            });
            if !hand
                && self.tool == Tool::Line
                && let Some(p) = ui.ctx().pointer_hover_pos()
                && page.contains(p)
            {
                let radius = self.width as f32 * self.zoom / 2.;
                painter.circle_stroke(p, radius, Stroke::new(2.0_f32, Color32::WHITE));
                painter.circle_stroke(p, radius, Stroke::new(1.0_f32, DARK));
            }
        }
    }

    fn top(&mut self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(32., 28.), Sense::hover());
            for (x, y) in [(0., 8.), (9., 3.), (18., 0.)] {
                ui.painter().line_segment(
                    [r.min + vec2(x, 23.), r.min + vec2(x + 10., y)],
                    Stroke::new(4.0_f32, MINT),
                );
            }
            ui.label(
                RichText::new("Weistos")
                    .size(21.)
                    .strong()
                    .color(Color32::WHITE),
            );
            ui.add_space(16.);
            if ui.button("New").clicked() {
                self.dimensions = Some((CanvasDialog::New, self.art.size))
            }
            if ui.button("Open").clicked() {
                self.open()
            }
            if ui
                .button("Save")
                .on_hover_text("Save project   Ctrl+S\nSave as   Ctrl+Shift+S")
                .clicked()
            {
                self.save("weistos", false)
            }
            ui.separator();
            if ui
                .add_enabled(!self.undo.is_empty(), Button::new("Undo"))
                .clicked()
            {
                self.history(false)
            }
            if ui
                .add_enabled(!self.redo.is_empty(), Button::new("Redo"))
                .clicked()
            {
                self.history(true)
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.menu_button(RichText::new("Export").color(MINT).strong(), |ui| {
                    for (label, ext) in [("PNG image", "png"), ("SVG vector", "svg")] {
                        if ui.button(label).clicked() {
                            ui.close_menu();
                            self.save(ext, true);
                        }
                    }
                });
                ui.add_space(16.);
                let name = self
                    .path
                    .as_ref()
                    .and_then(|p| p.file_stem())
                    .and_then(|v| v.to_str())
                    .unwrap_or("Untitled");
                ui.add(
                    Label::new(format!("{}{}", name, if self.dirty { " *" } else { "" }))
                        .truncate(),
                );
            });
        });
    }
    fn tools(&mut self, ui: &mut Ui) {
        ui.add_space(12.);
        for (t, name, k) in [
            (Tool::Line, "Line", "L"),
            (Tool::Color, "Color", "C"),
            (Tool::Select, "Select", "S"),
            (Tool::Hand, "Pan", "H"),
        ] {
            let (r, res) = ui.allocate_exact_size(vec2(62., 62.), Sense::click());
            if res.clicked() {
                self.choose(t)
            }
            let active = t == self.tool;
            let col = if active { DARK } else { Color32::WHITE };
            let paint = ui.painter();
            if active || res.hovered() {
                paint.rect_filled(r, 9., if active { MINT } else { Color32::from_gray(60) });
            }
            let c = r.center() - vec2(0., 8.);
            let s = Stroke::new(2.0_f32, col);
            match t {
                Tool::Line => {
                    let a = c + vec2(-10., 9.);
                    let b = c + vec2(10., -9.);
                    paint.line_segment([a, b], s);
                    for p in [a, b] {
                        paint.circle_filled(p, 3., col);
                    }
                }
                Tool::Select => {
                    let b = Rect::from_center_size(c, vec2(23., 18.));
                    paint.extend(eg::Shape::dashed_line(
                        &[b.min, b.right_top(), b.max, b.left_bottom(), b.min],
                        s,
                        4.,
                        3.,
                    ));
                }
                Tool::Color => {
                    paint.circle_stroke(c, 11., s);
                    paint.circle_filled(c + vec2(3., 3.), 6., col);
                }
                Tool::Hand => {
                    for v in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y] {
                        paint.arrow(c, v * 13., s);
                    }
                }
            }
            paint.text(
                r.center() + vec2(0., 16.),
                Align2::CENTER_CENTER,
                name,
                FontId::proportional(13.),
                col,
            );
            res.on_hover_text(format!("{name}   {k}"));
        }
    }
    fn panel(&mut self, ui: &mut Ui) {
        let heading = |ui: &mut Ui, s: &str| {
            ui.add_space(7.);
            ui.label(RichText::new(s).strong().color(DIM).size(12.));
        };
        if !ui.input(|i| i.pointer.any_down()) {
            self.editing_background = false;
        }
        let mut bg = self.art.background;
        for (name, rgb) in [("Ink", &mut self.rgb), ("Background", &mut bg)] {
            ui.horizontal(|ui| {
                ui.spacing_mut().interact_size = vec2(42., 28.);
                ui.color_edit_button_srgb(rgb);
                ui.label(name);
                let [r, g, b] = *rgb;
                ui.monospace(
                    RichText::new(format!("#{r:02X}{g:02X}{b:02X}"))
                        .small()
                        .color(DIM),
                );
            });
        }
        if bg != self.art.background {
            self.background(bg)
        }
        for row in [
            [0x191c25, 0x535868, 0x97a1b3, 0xd3d9e2, 0xf4eee2, 0xffffff],
            [0xe8435c, 0xfa8953, 0xffcf65, 0x63d099, 0x39baca, 0x487bf0],
            [0x823750, 0xac6445, 0xffba98, 0x237966, 0x8255df, 0xf485b9],
        ] {
            ui.horizontal(|ui| {
                for hex in row {
                    let [_, r, g, b] = i32::to_be_bytes(hex);
                    let (area, res) = ui.allocate_exact_size(Vec2::splat(27.), Sense::click());
                    ui.painter()
                        .rect_filled(area, 6., Color32::from_rgb(r, g, b));
                    if res.hovered() || self.rgb == [r, g, b] {
                        ui.painter().rect_stroke(
                            area.expand(2.),
                            7.,
                            Stroke::new(1.5_f32, MINT),
                            StrokeKind::Outside,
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
        heading(ui, "LINE WEIGHT");
        ui.horizontal(|ui| {
            ui.spacing_mut().slider_width = 115.;
            ui.add(
                Slider::new(&mut self.width, 0.25..=512.)
                    .logarithmic(true)
                    .suffix(" px")
                    .max_decimals(2),
            );
        });
        ui.horizontal(|ui| {
            for n in [1, 3, 6, 12, 24] {
                if ui
                    .add_sized(
                        [33., 25.],
                        Button::new(n.to_string()).selected(self.width == n as f64),
                    )
                    .clicked()
                {
                    self.width = n as f64
                }
            }
        });
        ui.add_space(5.);
        ui.separator();
        heading(ui, "LAYERS");
        let i = self.art.active;
        let count = self.art.layers.len();
        ui.horizontal(|ui| {
            ui.spacing_mut().button_padding.x = 6.;
            if ui.button("+ Add").clicked() {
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
            for (up, label, ok) in [(true, "Up", i + 1 < count), (false, "Down", i > 0)] {
                if ui.add_enabled(ok, Button::new(label)).clicked() {
                    let j = if up { i + 1 } else { i - 1 };
                    self.cancel();
                    self.checkpoint();
                    self.art.layers.swap(i, j);
                    self.art.active = j;
                }
            }
            if ui.add_enabled(count > 1, Button::new("Delete")).clicked() {
                self.cancel();
                self.checkpoint();
                self.art.layers.remove(i);
                self.art.active = i.min(count - 2);
            }
        });
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for j in (0..self.art.layers.len()).rev() {
                    let layer = &self.art.layers[j];
                    let mut visible = layer.visible;
                    let name = layer.name.clone();
                    let mut selected = false;
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut visible, "").on_hover_text("Show layer");
                        selected = ui
                            .add_sized(
                                [159., 32.],
                                Button::new(name).selected(self.art.active == j),
                            )
                            .clicked();
                    });
                    if selected {
                        self.cancel();
                        self.art.active = j
                    }
                    if visible != self.art.layers[j].visible {
                        self.cancel();
                        self.checkpoint();
                        self.art.layers[j].visible = visible;
                    }
                }
            });
    }
}
impl eframe::App for Studio {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.exit {
            if self.confirm() {
                self.exit = true
            } else {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose)
            }
        }
        self.keys(ctx);
        let frame = eg::Frame::new()
            .fill(PANEL)
            .inner_margin(Margin::symmetric(12, 6));
        TopBottomPanel::top("top")
            .exact_height(56.)
            .frame(frame)
            .show(ctx, |ui| self.top(ui));
        TopBottomPanel::bottom("status").exact_height(40.).frame(frame).show(ctx,|ui|{
            ui.horizontal_centered(|ui|{
                let [w,h]=self.art.size;
                if ui.button(format!("Resize  {w} x {h}")).on_hover_text("Canvas size   Ctrl+E").clicked(){
                    self.dimensions=Some((CanvasDialog::Resize,self.art.size));
                }
                if ui.button("Fit").clicked(){self.fit=true}
                if ui.button(format!("{:.0}%",self.zoom*100.)).on_hover_text("Reset to 100%").clicked(){self.pan=Vec2::ZERO;self.zoom=1.;self.fit=false}
                ui.checkbox(&mut self.grid,"Checkerboard");
                ui.separator();
                let hint=match self.tool{
                    Tool::Line=>"Left draws   /   Right erases   /   Alt + wheel: weight   /   Ctrl + wheel: zoom   /   Shift: snap",
                    Tool::Color=>"Click inside a closed outline to fill, or drag a lasso to shade just part of it.",
                    Tool::Select=>"Drag a box, then move it or drag its corner.   Ctrl+C / X / V   Delete   Esc",
                    Tool::Hand=>"Drag to pan   /   Hold Space in any tool   /   Ctrl + wheel to zoom",
                };
                if self.message.is_empty(){ui.add(Label::new(RichText::new(hint).color(DIM)).truncate());}
                else if ui.add(Label::new(RichText::new(&self.message).color(MINT)).truncate().sense(Sense::click())).clicked(){self.message.clear()}
            });
        });
        SidePanel::left("tools")
            .exact_width(82.)
            .resizable(false)
            .frame(frame.inner_margin(10))
            .show(ctx, |ui| self.tools(ui));
        SidePanel::right("panel")
            .exact_width(228.)
            .resizable(false)
            .frame(frame.inner_margin(16))
            .show(ctx, |ui| self.panel(ui));
        CentralPanel::default()
            .frame(eg::Frame::new().fill(DARK))
            .show(ctx, |ui| self.canvas(ui));
        if let Some((mode, mut size)) = self.dimensions {
            let mut keep = true;
            let resize = mode == CanvasDialog::Resize;
            eg::Modal::new(Id::new("dimensions")).show(ctx, |ui| {
                ui.heading(if resize {
                    "Resize canvas"
                } else {
                    "New canvas"
                });
                if resize {
                    ui.label("The top left stays fixed. Artwork keeps its size.");
                    ui.label("Shrinking hides artwork outside the canvas.");
                }
                for (n, title) in size.iter_mut().zip(["Width", "Height"]) {
                    ui.horizontal(|ui| {
                        ui.label(title);
                        ui.add(DragValue::new(n).range(1..=8192).suffix(" px"));
                    });
                }
                ui.horizontal(|ui| {
                    if resize && ui.button("Resize").clicked() {
                        self.resize(size);
                        keep = false;
                    }
                    if !resize && ui.button("Create").clicked() && self.confirm() {
                        self.reset(Art::new(size), None);
                        keep = false
                    }
                    if ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        keep = false
                    }
                });
            });
            self.dimensions = keep.then_some((mode, size));
        }
    }
}
#[cfg(test)]
mod tests;
