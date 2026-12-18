// Headless screenshot renderer used only by tests. Rasterizes the actual egui
// tessellated draw list, including the real font atlas and loaded artwork.
use eframe::egui::{
    self,
    epaint::{ImageData, Primitive},
    Color32, TextureId,
};
use std::collections::HashMap;
#[derive(Default)]
pub struct Renderer {
    textures: HashMap<TextureId, ([usize; 2], Vec<Color32>)>,
}
impl Renderer {
    pub fn render(
        &mut self,
        ctx: &egui::Context,
        out: egui::FullOutput,
        w: usize,
        h: usize,
    ) -> image::RgbaImage {
        for (id, d) in out.textures_delta.set {
            let size = d.image.size();
            let pixels: Vec<Color32> = match d.image {
                ImageData::Color(img) => img.pixels.clone(),
                ImageData::Font(img) => img.srgba_pixels(None).collect(),
            };
            if let Some(pos) = d.pos {
                if let Some((sz, t)) = self.textures.get_mut(&id) {
                    for y in 0..size[1] {
                        let a = (pos[1] + y) * sz[0] + pos[0];
                        t[a..a + size[0]].copy_from_slice(&pixels[y * size[0]..(y + 1) * size[0]]);
                    }
                }
            } else {
                self.textures.insert(id, (size, pixels));
            }
        }
        let mut rgb = vec![[0u8, 0, 0, 255]; w * h];
        for clipped in ctx.tessellate(out.shapes, out.pixels_per_point) {
            let Primitive::Mesh(mesh) = clipped.primitive else {
                continue;
            };
            let Some((ts, tp)) = self.textures.get(&mesh.texture_id) else {
                continue;
            };
            let clip = clipped.clip_rect;
            for tri in mesh.indices.chunks_exact(3) {
                let a = mesh.vertices[tri[0] as usize];
                let b = mesh.vertices[tri[1] as usize];
                let c = mesh.vertices[tri[2] as usize];
                let (a0, b0, c0) = (a.pos, b.pos, c.pos);
                let cross = |x: egui::Vec2, y: egui::Vec2| x.x * y.y - x.y * y.x;
                let den = cross(b0 - a0, c0 - a0);
                if den.abs() < 0.0001 {
                    continue;
                }
                let left = a0.x.min(b0.x).min(c0.x).floor().max(clip.min.x).max(0.) as usize;
                let right =
                    a0.x.max(b0.x)
                        .max(c0.x)
                        .ceil()
                        .min(clip.max.x)
                        .min(w as f32) as usize;
                let top = a0.y.min(b0.y).min(c0.y).floor().max(clip.min.y).max(0.) as usize;
                let bottom =
                    a0.y.max(b0.y)
                        .max(c0.y)
                        .ceil()
                        .min(clip.max.y)
                        .min(h as f32) as usize;
                for y in top..bottom {
                    for x in left..right {
                        let p = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
                        let f = cross(b0 - p, c0 - p) / den;
                        let g = cross(c0 - p, a0 - p) / den;
                        let k = 1. - f - g;
                        if f < 0. || g < 0. || k < 0. {
                            continue;
                        }
                        let uv = a.uv.to_vec2() * f + b.uv.to_vec2() * g + c.uv.to_vec2() * k;
                        let ux =
                            (uv.x * ts[0] as f32).floor().clamp(0., (ts[0] - 1) as f32) as usize;
                        let uy =
                            (uv.y * ts[1] as f32).floor().clamp(0., (ts[1] - 1) as f32) as usize;
                        let tex = tp[uy * ts[0] + ux].to_array();
                        let aa = a.color.to_array();
                        let bb = b.color.to_array();
                        let cc = c.color.to_array();
                        let mut src = [0.; 4];
                        for n in 0..4 {
                            src[n] = (aa[n] as f32 * f + bb[n] as f32 * g + cc[n] as f32 * k)
                                * (tex[n] as f32 / 255.);
                        }
                        let dst = &mut rgb[y * w + x];
                        let alpha = src[3] / 255.;
                        for n in 0..3 {
                            dst[n] = (src[n] + dst[n] as f32 * (1. - alpha)).clamp(0., 255.) as u8;
                        }
                    }
                }
            }
        }
        for id in out.textures_delta.free {
            self.textures.remove(&id);
        }
        image::RgbaImage::from_raw(w as u32, h as u32, rgb.into_iter().flatten().collect()).unwrap()
    }
}
