//! A small software path for egui's colored shapes and glyph atlas.
//! Coordinates use 1/16 pixel units and a top-left rule to avoid double blending seams.
use egui::{
    epaint::{ClippedPrimitive, ImageDelta, Primitive, Vertex},
    ImageData, TextureId,
};
#[derive(Default)]
pub struct Canvas {
    tex: Vec<u8>,
    stride: usize,
    pub rgba: Vec<u8>,
}
fn mul(a: u8, b: u8) -> u8 {
    ((a as u32 * b as u32 + 127) / 255) as u8
}
fn over(px: &mut [u8], c: [u8; 4]) {
    if c[3] == 255 {
        px.copy_from_slice(&c);
        return;
    }
    for i in 0..4 {
        px[i] = c[i].saturating_add(mul(px[i], 255 - c[3]));
    }
}
type Point = (i64, i64);
fn edge(a: Point, b: Point, q: Point) -> i64 {
    (b.0 - a.0) * (q.1 - a.1) - (b.1 - a.1) * (q.0 - a.0)
}
fn inclusive(a: Point, b: Point) -> bool {
    a.1 > b.1 || (a.1 == b.1 && a.0 < b.0)
}
impl Canvas {
    fn update(&mut self, delta: ImageDelta) {
        let [w, h] = delta.image.size();
        let [x, y] = delta.pos.unwrap_or([0, 0]);
        if delta.pos.is_none() {
            self.stride = w;
            self.tex = vec![0; w * h];
        }
        let bytes = match delta.image {
            ImageData::Font(font) => font.srgba_pixels(None).map(|p| p.a()).collect::<Vec<_>>(),
            ImageData::Color(img) => img.pixels.iter().map(|p| p.a()).collect(),
        };
        for (i, row) in bytes.chunks_exact(w).enumerate() {
            let at = (i + y) * self.stride + x;
            self.tex[at..at + w].copy_from_slice(row);
        }
    }
    pub fn render(
        &mut self,
        size: [usize; 2],
        scale: f32,
        delta: egui::TexturesDelta,
        shapes: Vec<ClippedPrimitive>,
    ) {
        for (id, part) in delta.set {
            if id == TextureId::default() {
                self.update(part)
            }
        }
        let [w, h] = size;
        self.rgba.resize(w * h * 4, 0);
        self.rgba.fill(0);
        for item in shapes {
            let Primitive::Mesh(mesh) = item.primitive else {
                continue;
            };
            if mesh.texture_id != TextureId::default() {
                continue;
            }
            let r = item.clip_rect;
            let rect = [
                (r.min.x * scale).round() as usize,
                (r.min.y * scale).round() as usize,
                w.min((r.max.x * scale).round() as usize),
                h.min((r.max.y * scale).round() as usize),
            ];
            for tri in mesh.indices.chunks_exact(3) {
                let v = [tri[0], tri[1], tri[2]].map(|i| mesh.vertices[i as usize]);
                self.triangle(w, scale, rect, v);
            }
        }
    }
    fn triangle(&mut self, w: usize, scale: f32, clip: [usize; 4], mut v: [Vertex; 3]) {
        let mut q = v.map(|p| {
            (
                (p.pos.x * scale * 16.).round() as i64,
                (p.pos.y * scale * 16.).round() as i64,
            )
        });
        let det = edge(q[0], q[1], q[2]);
        if det == 0 {
            return;
        }
        if det < 0 {
            q.swap(1, 2);
            v.swap(1, 2)
        }
        let [a, b, c] = q;
        let l = clip[0].max((a.0.min(b.0).min(c.0).max(0) / 16) as usize);
        let t = clip[1].max((a.1.min(b.1).min(c.1).max(0) / 16) as usize);
        let r = clip[2].min(((a.0.max(b.0).max(c.0) + 15).max(0) / 16) as usize);
        let bot = clip[3].min(((a.1.max(b.1).max(c.1) + 15).max(0) / 16) as usize);
        if l >= r || t >= bot {
            return;
        }
        let uv = v.map(|vx| vx.uv);
        let color = v.map(|vx| vx.color.to_array());
        let solid = color[0] == color[1] && color[1] == color[2];
        let glyph = uv.iter().any(|p| p.x != 0. || p.y != 0.);
        let inv = 1. / det.unsigned_abs() as f32;
        let allowed = [inclusive(b, c), inclusive(c, a), inclusive(a, b)];
        let stride = self.stride.max(1);
        let th = self.tex.len() / stride;
        for y in t..bot {
            let row = &mut self.rgba[y * w * 4..(y + 1) * w * 4];
            for x in l..r {
                let xy = (x as i64 * 16 + 8, y as i64 * 16 + 8);
                let weights = [edge(b, c, xy), edge(c, a, xy), edge(a, b, xy)];
                if (0..3).any(|i| weights[i] < 0 || (weights[i] == 0 && !allowed[i])) {
                    continue;
                }
                let f = weights.map(|a| a as f32 * inv);
                let mut rgba = color[0];
                if !solid {
                    for (i, s) in rgba.iter_mut().enumerate() {
                        *s = (f[0] * color[0][i] as f32
                            + f[1] * color[1][i] as f32
                            + f[2] * color[2][i] as f32
                            + 0.5) as u8;
                    }
                }
                if glyph {
                    let u = (uv[0].x * f[0] + uv[1].x * f[1] + uv[2].x * f[2]) * stride as f32;
                    let v = (uv[0].y * f[0] + uv[1].y * f[1] + uv[2].y * f[2]) * th as f32;
                    let i = (v as usize) * stride + u as usize;
                    let alpha = self.tex.get(i).copied().unwrap_or(0);
                    if alpha == 0 {
                        continue;
                    }
                    for c in &mut rgba {
                        *c = mul(*c, alpha);
                    }
                }
                over(&mut row[x * 4..x * 4 + 4], rgba);
            }
        }
    }
    #[cfg(feature = "showcase")]
    pub fn image(&self, size: [usize; 2]) -> egui::ColorImage {
        egui::ColorImage::from_rgba_premultiplied(size, &self.rgba)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_edge_blends_once() {
        let mut canvas = Canvas::default();
        let mut m = egui::Mesh::default();
        m.add_colored_rect(
            egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(8., 8.)),
            egui::Color32::from_white_alpha(90),
        );
        canvas.render(
            [9, 9],
            1.,
            Default::default(),
            vec![ClippedPrimitive {
                clip_rect: egui::Rect::EVERYTHING,
                primitive: Primitive::Mesh(m),
            }],
        );
        for (i, p) in canvas.rgba.chunks_exact(4).enumerate() {
            assert_eq!(p[3], if i / 9 < 8 && i % 9 < 8 { 90 } else { 0 });
        }
    }
}
