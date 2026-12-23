#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod art;
use art::*;
use eframe::egui::{self as eg, *};
use std::{fs, path::PathBuf};

mod interface;
use interface::{ACCENT, DARK};

fn main() -> eframe::Result {
    let mut icon = Art::new([64, 64]);
    icon.layer()
        .paint(rect([0., 0.], [64., 64.]), Some([16, 17, 18]), false);
    for (x, y) in [(9., 24.), (25., 16.), (41., 10.)] {
        icon.layer().paint(
            line([x, 51.], [x + 14., y], 8.),
            Some([242, 243, 244]),
            true,
        );
    }
    let mut options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_decorations(false)
            .with_resizable(true)
            .with_icon(IconData {
                rgba: icon.raster([64, 64], 1., [0., 0.]).take(),
                width: 64,
                height: 64,
            })
            .with_inner_size([1280., 840.])
            .with_min_inner_size([860., 600.]),
        ..Default::default()
    };
    // Prefer DX12 on Windows. The other presentation paths can leave the old
    // window footprint visible after switching a borderless window to fullscreen.
    if cfg!(target_os = "windows")
        && let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup
    {
        setup.native_adapter_selector = Some(std::sync::Arc::new(|adapters, surface| {
            adapters
                .iter()
                .filter(|a| surface.is_none_or(|s| a.is_surface_supported(s)))
                .min_by_key(|a| {
                    let info = a.get_info();
                    (
                        info.device_type == eframe::wgpu::DeviceType::Cpu,
                        info.backend != eframe::wgpu::Backend::Dx12,
                    )
                })
                .cloned()
                .ok_or_else(|| "No compatible display adapter".to_owned())
        }));
    }
    eframe::run_native(
        "Weistos",
        options,
        Box::new(|cc| {
            interface::style(&cc.egui_ctx);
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
struct WindowedView {
    maximized: bool,
    fit: bool,
    zoom: f32,
    pan: Vec2,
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
    collapsed: bool,
    windowed: Option<WindowedView>,
    redraws: u8,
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
            collapsed: false,
            windowed: None,
            redraws: 0,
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
        if let Some(view) = &mut self.windowed {
            view.fit = true;
        }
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
    fn toggle_fullscreen(&mut self, ctx: &Context) {
        self.cancel();
        if let Some(old) = self.windowed.take() {
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
            if old.maximized {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
            }
            self.zoom = old.zoom;
            self.pan = old.pan;
            self.fit = old.fit;
        } else {
            let maximized = ctx.input(|i| i.viewport().maximized == Some(true));
            self.windowed = Some(WindowedView {
                maximized,
                fit: self.fit,
                zoom: self.zoom,
                pan: self.pan,
            });
            // Windows clamps maximized borderless windows to the monitor work area.
            if maximized {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
            }
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(true));
            self.fit = true;
        }
        // Present the resized surface through all buffered frames, even when idle.
        self.redraws = 6;
        ctx.request_repaint();
    }

    fn keys(&mut self, ctx: &Context) {
        if self.windowed.is_some() && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.dimensions = None;
            self.toggle_fullscreen(ctx);
            return;
        }
        if ctx.wants_keyboard_input() || self.dimensions.is_some() {
            return;
        }
        let key = |k| ctx.input(|i| i.key_pressed(k));
        if ctx.input(|i| {
            i.events.iter().any(|e| {
                matches!(
                    e,
                    Event::Key {
                        key: Key::F11,
                        pressed: true,
                        repeat: false,
                        ..
                    }
                )
            })
        }) {
            self.toggle_fullscreen(ctx);
            return;
        }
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
            if key(Key::B) {
                self.collapsed = !self.collapsed;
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
            let margin = if self.windowed.is_some() { 0. } else { 72. };
            self.zoom = ((view.size() - Vec2::splat(margin)) / self.size())
                .min_elem()
                .max(0.01);
            self.pan = Vec2::ZERO;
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
                        self.fit = false;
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
                    self.fit = false;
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
        let hover = resp.hovered()
            && !(self.windowed.is_some()
                && ui
                    .ctx()
                    .pointer_hover_pos()
                    .is_some_and(|p| interface::exit_rect(view).contains(p)));
        let page = self.pointer(ui, view, hover);
        let painter = ui.painter();
        let visible = page.intersect(view);
        if visible.is_positive() {
            for i in 1..=12 {
                painter.rect_filled(
                    page.translate(vec2(0., 3.)).expand(i as f32),
                    i as u8,
                    Color32::from_black_alpha(7),
                );
            }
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
                    painter.add(eg::Shape::closed_line(points, Stroke::new(1.5_f32, ACCENT)));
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
                Stroke::new(1.5_f32, ACCENT),
                5.,
                4.,
            ));
            painter.rect_filled(Rect::from_center_size(r.max, Vec2::splat(10.)), 2., ACCENT);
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
        self.workspace(ctx);
        if self.redraws > 0 {
            self.redraws -= 1;
            ctx.request_repaint_after(std::time::Duration::from_millis(32));
        }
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
