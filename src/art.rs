use i_overlay::{
    core::{fill_rule::FillRule, overlay_rule::OverlayRule::*},
    float::single::SingleFloatOverlay,
};
use serde::{Deserialize, Serialize};
use std::{fmt::Write, sync::Arc};
use tiny_skia as sk;

pub type Point = [f64; 2];
pub type Shape = Vec<Vec<Point>>;
pub type Shapes = Vec<Shape>;
pub type Rgb = [u8; 3];

#[derive(Clone, Serialize, Deserialize)]
pub struct Mark {
    pub rgb: Rgb,
    pub ink: bool,
    pub paths: Arc<Shapes>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Layer {
    pub name: String,
    pub visible: bool,
    pub marks: Vec<Mark>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Art {
    pub size: [u32; 2],
    #[serde(default = "white")]
    pub background: Rgb,
    pub layers: Vec<Layer>,
    pub active: usize,
}
fn white() -> Rgb {
    [255; 3]
}

pub fn rect([x, y]: Point, [u, v]: Point) -> Shapes {
    vec![vec![vec![[x, y], [u, y], [u, v], [x, v]]]]
}

pub fn line(a: Point, b: Point, width: f64) -> Shapes {
    let angle = (b[1] - a[1]).atan2(b[0] - a[0]);
    let n = (width.sqrt() * 4.).ceil().clamp(12., 64.) as usize;
    let mut ring = Vec::new();
    for (end, center) in [b, a].into_iter().enumerate() {
        for i in 0..=n {
            let theta = angle + std::f64::consts::PI * (end as f64 - 0.5 + i as f64 / n as f64);
            ring.push([
                center[0] + width * 0.5 * theta.cos(),
                center[1] + width * 0.5 * theta.sin(),
            ]);
        }
    }
    vec![vec![ring]]
}

fn contains(shape: &Shape, [x, y]: Point) -> bool {
    let mut inside = false;
    for ring in shape {
        let mut a = ring[ring.len() - 1];
        for &b in ring {
            if (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] {
                inside = !inside;
            }
            a = b;
        }
    }
    inside
}

pub fn shade(area: &Shapes, lasso: &[Point]) -> Shapes {
    if lasso.len() < 3 {
        return area.clone();
    }
    area.overlay(&lasso, Intersect, FillRule::EvenOdd)
}

fn bounds(paths: &Shapes) -> [Point; 2] {
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for p in paths.iter().flatten().flatten() {
        for i in 0..2 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    [lo, hi]
}

impl Layer {
    pub fn new(i: usize) -> Self {
        Self {
            name: format!("Layer {i}"),
            visible: true,
            marks: vec![],
        }
    }
    pub fn paint(&mut self, paths: Shapes, color: Option<Rgb>, ink: bool) {
        if paths.is_empty() {
            return;
        }
        if let Some(rgb) = color {
            self.marks.push(Mark {
                rgb,
                ink,
                paths: Arc::new(paths),
            });
        } else {
            let [lo, hi] = bounds(&paths);
            self.marks.retain_mut(|m| {
                // Keep untouched marks bit-for-bit identical during repeated cuts.
                let [a, b] = bounds(&m.paths);
                if (0..2).any(|i| b[i] < lo[i] || a[i] > hi[i]) {
                    return true;
                }
                let remain = m
                    .paths
                    .as_ref()
                    .overlay(&paths, Difference, FillRule::NonZero);
                if remain.is_empty() {
                    return false;
                }
                if remain != *m.paths {
                    m.paths = Arc::new(remain)
                }
                true
            });
        }
    }
    pub fn copy(&self, region: &Shapes) -> Vec<Mark> {
        self.marks
            .iter()
            .filter_map(|m| {
                let part = m
                    .paths
                    .as_ref()
                    .overlay(region, Intersect, FillRule::NonZero);
                (!part.is_empty()).then(|| Mark {
                    paths: Arc::new(part),
                    ..m.clone()
                })
            })
            .collect()
    }
}

pub fn transform(marks: &mut [Mark], offset: Point, scale: Point) {
    for m in marks {
        for p in Arc::make_mut(&mut m.paths).iter_mut().flatten().flatten() {
            for i in 0..2 {
                p[i] = p[i] * scale[i] + offset[i]
            }
        }
    }
}

impl Art {
    pub fn new(size: [u32; 2]) -> Self {
        Self {
            size,
            background: white(),
            layers: vec![Layer::new(1)],
            active: 0,
        }
    }
    pub fn valid(&self) -> bool {
        self.size.iter().all(|n| (1..=8192).contains(n))
            && self.active < self.layers.len()
            && self.layers.iter().flat_map(|l| &l.marks).all(|m| {
                m.paths.iter().all(|s| {
                    !s.is_empty()
                        && s.iter()
                            .all(|r| r.len() >= 3 && r.iter().flatten().all(|v| v.abs() < 1e7))
                })
            })
    }
    pub fn layer(&mut self) -> &mut Layer {
        &mut self.layers[self.active]
    }
    pub fn end(&self) -> Point {
        self.size.map(f64::from)
    }
    fn visible(&self) -> impl Iterator<Item = &Mark> {
        self.layers
            .iter()
            .filter(|l| l.visible)
            .flat_map(|l| &l.marks)
    }
    // Subtract the union of linework from a padded page. The component
    // touching the frame is outside. Previous shading never seals a gap.
    pub fn enclosed(&self, seed: Point) -> Option<Shapes> {
        let ink: Shapes = self
            .visible()
            .filter(|m| m.ink)
            .flat_map(|m| m.paths.iter().cloned())
            .collect();
        let [w, h] = self.end();
        let page = rect([0., 0.], [w, h]);
        let clipped = ink.overlay(&page, Intersect, FillRule::NonZero);
        rect([-1., -1.], [w + 1., h + 1.])
            .overlay(&clipped, Difference, FillRule::NonZero)
            .into_iter()
            .find(|s| !s[0].iter().any(|p| p[0] < -0.5) && contains(s, seed))
            .map(|s| vec![s])
    }
    pub fn raster(&self, size: [u32; 2], zoom: f32, offset: [f32; 2]) -> sk::Pixmap {
        let mut pix = sk::Pixmap::new(size[0], size[1]).unwrap();
        let mut paint = sk::Paint::default();
        for m in self.visible() {
            let mut path = sk::PathBuilder::new();
            for ring in m.paths.iter().flatten() {
                path.move_to(ring[0][0] as f32, ring[0][1] as f32);
                for &[x, y] in &ring[1..] {
                    path.line_to(x as f32, y as f32)
                }
                path.close();
            }
            let [r, g, b] = m.rgb;
            paint.set_color_rgba8(r, g, b, 255);
            if let Some(p) = path.finish() {
                pix.fill_path(
                    &p,
                    &paint,
                    sk::FillRule::EvenOdd,
                    sk::Transform::from_row(zoom, 0., 0., zoom, offset[0], offset[1]),
                    None,
                );
            }
        }
        pix
    }
    pub fn svg(&self) -> String {
        let [w, h] = self.size;
        let mut out = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" fill-rule="evenodd">"#
        );
        for (i, l) in self.layers.iter().enumerate().filter(|(_, l)| l.visible) {
            writeln!(out, "<g id=\"layer-{}\">", i + 1).unwrap();
            for m in &l.marks {
                let [r, g, b] = m.rgb;
                write!(out, "<path fill=\"#{r:02x}{g:02x}{b:02x}\" d=\"").unwrap();
                for ring in m.paths.iter().flatten() {
                    for (j, [x, y]) in ring.iter().enumerate() {
                        write!(out, "{}{x:.5} {y:.5}", if j == 0 { "M" } else { "L" }).unwrap();
                    }
                    out.push('Z');
                }
                out.push_str("\"/>\n");
            }
            out.push_str("</g>\n");
        }
        out.push_str("</svg>");
        out
    }
}
