//! Offscreen rendering for tests: run the panel in an egui context with no window,
//! tessellate, and fill the triangles in software. `MPC_PANEL_PNG_DIR=<dir>` writes PNGs.

use std::collections::HashMap;
use std::path::Path;

use egui::epaint::{ClippedPrimitive, ImageData, Primitive, TextureId};
use egui::{Color32, Context, Event, Pos2, RawInput, Rect, ViewportId, vec2};

use super::Panel;
use super::demo::DemoModel;
use super::model::{PanelAction, PanelModel};

struct Texture {
    size: [usize; 2],
    pixels: Vec<Color32>,
}

pub struct Canvas {
    pub width: usize,
    pub height: usize,
    /// Premultiplied RGBA, 0..1.
    px: Vec<[f32; 4]>,
}

impl Canvas {
    pub fn rgb(&self, x: usize, y: usize) -> [u8; 3] {
        let p = self.px[y * self.width + x];
        [0, 1, 2].map(|i| (p[i].clamp(0.0, 1.0) * 255.0).round() as u8)
    }

    pub fn write_png(&self, path: &Path) {
        let file = std::fs::File::create(path).unwrap();
        let mut enc = png::Encoder::new(
            std::io::BufWriter::new(file),
            self.width as u32,
            self.height as u32,
        );
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().unwrap();
        let data: Vec<u8> = (0..self.width * self.height)
            .flat_map(|i| self.rgb(i % self.width, i / self.width))
            .collect();
        w.write_image_data(&data).unwrap();
    }

    /// Blends a disc of `rgba` (straight alpha) between radii `inner` and `outer`, in pixels.
    pub fn ring(&mut self, centre: Pos2, inner: f32, outer: f32, rgba: [f32; 4]) {
        let (x0, x1) = (
            (centre.x - outer - 1.0).max(0.0) as usize,
            centre.x + outer + 1.0,
        );
        let (y0, y1) = (
            (centre.y - outer - 1.0).max(0.0) as usize,
            centre.y + outer + 1.0,
        );
        for y in y0..(y1 as usize).min(self.height) {
            for x in x0..(x1 as usize).min(self.width) {
                let d = Pos2::new(x as f32 + 0.5, y as f32 + 0.5).distance(centre);
                let cover = (outer - d + 0.5).clamp(0.0, 1.0) * (d - inner + 0.5).clamp(0.0, 1.0);
                let a = rgba[3] * cover;
                let dst = &mut self.px[y * self.width + x];
                for i in 0..3 {
                    dst[i] = rgba[i] * a + dst[i] * (1.0 - a);
                }
            }
        }
    }

    fn sample(tex: &Texture, u: f32, v: f32) -> [f32; 4] {
        let [w, h] = tex.size;
        let x = (u * w as f32 - 0.5).clamp(0.0, (w - 1) as f32);
        let y = (v * h as f32 - 0.5).clamp(0.0, (h - 1) as f32);
        let (x0, y0) = (x.floor() as usize, y.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let at = |x: usize, y: usize| {
            tex.pixels[y * w + x]
                .to_array()
                .map(|c| f32::from(c) / 255.0)
        };
        let (a, b, c, d) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
        std::array::from_fn(|i| {
            let top = a[i] + (b[i] - a[i]) * fx;
            let bot = c[i] + (d[i] - c[i]) * fx;
            top + (bot - top) * fy
        })
    }

    fn fill(
        &mut self,
        prims: &[ClippedPrimitive],
        textures: &HashMap<TextureId, Texture>,
        ppp: f32,
        only: Rect,
    ) {
        for p in prims {
            let Primitive::Mesh(mesh) = &p.primitive else {
                continue;
            };
            let Some(tex) = textures.get(&mesh.texture_id) else {
                continue;
            };
            let clip = Rect::from_min_max(
                (p.clip_rect.min.to_vec2() * ppp).to_pos2(),
                (p.clip_rect.max.to_vec2() * ppp).to_pos2(),
            )
            .intersect(only);
            for tri in mesh.indices.as_chunks::<3>().0 {
                let v = [0, 1, 2].map(|i| mesh.vertices[tri[i] as usize]);
                let pos = v.map(|v| Pos2::new(v.pos.x * ppp, v.pos.y * ppp));
                let edge = |a: Pos2, b: Pos2, p: Pos2| {
                    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
                };
                let area = edge(pos[0], pos[1], pos[2]);
                if area.abs() < 1e-9 {
                    continue;
                }
                let min_x = pos
                    .iter()
                    .map(|p| p.x)
                    .fold(f32::MAX, f32::min)
                    .max(clip.min.x)
                    .max(0.0)
                    .floor() as usize;
                let max_x = pos
                    .iter()
                    .map(|p| p.x)
                    .fold(f32::MIN, f32::max)
                    .min(clip.max.x)
                    .min(self.width as f32)
                    .ceil() as usize;
                let min_y = pos
                    .iter()
                    .map(|p| p.y)
                    .fold(f32::MAX, f32::min)
                    .max(clip.min.y)
                    .max(0.0)
                    .floor() as usize;
                let max_y = pos
                    .iter()
                    .map(|p| p.y)
                    .fold(f32::MIN, f32::max)
                    .min(clip.max.y)
                    .min(self.height as f32)
                    .ceil() as usize;
                let colours = v.map(|v| v.color.to_array().map(|c| f32::from(c) / 255.0));
                for y in min_y..max_y {
                    for x in min_x..max_x {
                        let c = Pos2::new(x as f32 + 0.5, y as f32 + 0.5);
                        if !clip.contains(c) {
                            continue;
                        }
                        let w0 = edge(pos[1], pos[2], c) / area;
                        let w1 = edge(pos[2], pos[0], c) / area;
                        let w2 = 1.0 - w0 - w1;
                        if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                            continue;
                        }
                        let u = w0 * v[0].uv.x + w1 * v[1].uv.x + w2 * v[2].uv.x;
                        let vv = w0 * v[0].uv.y + w1 * v[1].uv.y + w2 * v[2].uv.y;
                        let t = Self::sample(tex, u, vv);
                        let src: [f32; 4] = std::array::from_fn(|i| {
                            (w0 * colours[0][i] + w1 * colours[1][i] + w2 * colours[2][i]) * t[i]
                        });
                        let dst = &mut self.px[y * self.width + x];
                        for i in 0..4 {
                            dst[i] = src[i] + dst[i] * (1.0 - src[3]);
                        }
                    }
                }
            }
        }
    }
}

/// An egui context with no window, kept across frames on a clock that only moves forward.
pub struct Stage {
    ctx: Context,
    textures: HashMap<TextureId, Texture>,
    size: [f32; 2],
    ppp: f32,
    pub time: f64,
    /// Points the system covers at the top and the bottom of the screen.
    pub covered: [f32; 2],
    last: Option<egui::FullOutput>,
}

impl Stage {
    pub fn new(size: [f32; 2], ppp: f32, time: f64) -> Stage {
        Stage {
            ctx: Context::default(),
            textures: HashMap::new(),
            size,
            ppp,
            time,
            covered: [0.0; 2],
            last: None,
        }
    }

    /// Runs one frame at the current time with `events`, then moves the clock on by `dt`.
    pub fn frame(&mut self, events: Vec<Event>, dt: f64, mut ui: impl FnMut(&mut egui::Ui)) {
        let mut raw = RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                vec2(self.size[0], self.size[1]),
            )),
            time: Some(self.time),
            events,
            safe_area_insets: Some(egui::SafeAreaInsets(egui::epaint::MarginF32 {
                top: self.covered[0],
                bottom: self.covered[1],
                ..Default::default()
            })),
            ..RawInput::default()
        };
        raw.viewports
            .entry(ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(self.ppp);
        let mut out = self.ctx.run_ui(raw, |u| ui(u));
        for (id, deltas) in &out.textures_delta.set {
            for delta in deltas {
                let ImageData::Color(img) = &delta.image;
                match delta.pos {
                    None => {
                        self.textures.insert(
                            *id,
                            Texture {
                                size: [img.width(), img.height()],
                                pixels: img.pixels().to_vec(),
                            },
                        );
                    }
                    Some([px, py]) => {
                        let t = self.textures.get_mut(id).unwrap();
                        for y in 0..img.height() {
                            for x in 0..img.width() {
                                t.pixels[(py + y) * t.size[0] + px + x] =
                                    img.pixels()[y * img.width() + x];
                            }
                        }
                    }
                }
            }
        }
        out.textures_delta.clear();
        self.last = Some(out);
        self.time += dt;
    }

    /// The last frame's pixels.
    pub fn canvas(&self) -> Canvas {
        self.canvas_in(Rect::EVERYTHING)
    }

    /// The last frame's pixels inside `area` (points); black elsewhere. Quicker than all.
    pub fn canvas_in(&self, area: Rect) -> Canvas {
        let out = self.last.as_ref().expect("a frame was run");
        let ppp = out.pixels_per_point;
        let prims = self.ctx.tessellate(out.shapes.clone(), ppp);
        let (w, h) = (
            (self.size[0] * ppp).round() as usize,
            (self.size[1] * ppp).round() as usize,
        );
        let mut canvas = Canvas {
            width: w,
            height: h,
            px: vec![[0.0, 0.0, 0.0, 1.0]; w * h],
        };
        let only = if area == Rect::EVERYTHING {
            area
        } else {
            Rect::from_min_max(
                (area.min.to_vec2() * ppp).to_pos2(),
                (area.max.to_vec2() * ppp).to_pos2(),
            )
        };
        canvas.fill(&prims, &self.textures, ppp, only);
        canvas
    }
}

/// Renders `frames` (each a list of input events) and returns the last frame's pixels.
pub fn render<M: PanelModel>(
    panel: &mut Panel<M>,
    size: [f32; 2],
    ppp: f32,
    frames: &[Vec<Event>],
) -> (Canvas, Vec<PanelAction>) {
    let mut stage = Stage::new(size, ppp, 1.0);
    let mut actions = Vec::new();
    stage.frame(Vec::new(), 0.016, |ui| actions.extend(panel.show(ui)));
    for events in frames {
        stage.frame(events.clone(), 0.016, |ui| actions.extend(panel.show(ui)));
    }
    (stage.canvas(), actions)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel::layout::Layout;
    use crate::panel::palette;
    use egui::{Modifiers, PointerButton};

    fn close(a: [u8; 3], b: Color32, tol: i32) -> bool {
        (0..3).all(|i| (i32::from(a[i]) - i32::from(b.to_array()[i])).abs() <= tol)
    }

    #[test]
    fn the_panel_renders_offscreen_with_pads_display_and_text() {
        let mut panel = Panel::new(DemoModel::with_drum_names());
        let size = [400.0, 860.0];
        let (canvas, _) = render(&mut panel, size, 1.0, &[]);
        let layout = Layout::new(Rect::from_min_size(Pos2::ZERO, vec2(size[0], size[1])));
        let pad = layout.pad_rect(5);
        let at = pad.left_top() + vec2(pad.width() * 0.1, pad.height() * 0.45);
        assert!(
            close(canvas.rgb(at.x as usize, at.y as usize), palette::PAD, 6),
            "{:?}",
            canvas.rgb(at.x as usize, at.y as usize)
        );
        let d = layout.display.center();
        let lcd = canvas.rgb(d.x as usize, d.y as usize);
        assert!(lcd.iter().all(|c| *c < 120), "{lcd:?}");
        let text_pixels = (0..canvas.width * canvas.height)
            .filter(|i| {
                canvas
                    .rgb(i % canvas.width, i / canvas.width)
                    .iter()
                    .all(|c| *c > 200)
            })
            .count();
        assert!(text_pixels > 500, "{text_pixels}");
    }

    #[test]
    fn write_pngs_for_review() {
        let Ok(dir) = std::env::var("MPC_PANEL_PNG_DIR") else {
            return;
        };
        let dir = Path::new(&dir);
        std::fs::create_dir_all(dir).unwrap();
        let sizes: [(&str, [f32; 2], f32); 5] = [
            ("1280x800", [1280.0, 800.0], 1.0),
            ("800x1280", [800.0, 1280.0], 1.0),
            ("1920x1200", [1920.0, 1200.0], 1.0),
            ("2560x1600@2x", [1280.0, 800.0], 2.0),
            ("400x860", [400.0, 860.0], 1.0),
        ];
        let click = |pos: Pos2, pressed: bool| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        for (name, size, ppp) in sizes {
            let layout = Layout::new(Rect::from_min_size(Pos2::ZERO, vec2(size[0], size[1])));
            let at = |id: &str| layout.get(id).unwrap().rect.center();
            let mut panel = Panel::new(DemoModel::with_drum_names());
            render(&mut panel, size, ppp, &[])
                .0
                .write_png(&dir.join(format!("{name}-sample.png")));
            let mut panel = Panel::new(DemoModel::with_drum_names());
            let frames = vec![vec![click(at("shift"), true), click(at("shift"), false)]];
            render(&mut panel, size, ppp, &frames)
                .0
                .write_png(&dir.join(format!("{name}-shift.png")));
            let mut panel = Panel::new(DemoModel::with_drum_names());
            let frames = vec![
                vec![click(at("seq"), true), click(at("seq"), false)],
                vec![click(at("seqrecord"), true), click(at("seqrecord"), false)],
                vec![click(at("pad6"), true)],
            ];
            render(&mut panel, size, ppp, &frames)
                .0
                .write_png(&dir.join(format!("{name}-seq-armed.png")));
            let mut panel = Panel::new(DemoModel::with_drum_names());
            panel.model.act(PanelAction::Press {
                control: "seq",
                contact: super::super::model::Contact::Mouse,
                shift: false,
            });
            panel.model.act(PanelAction::Press {
                control: "play",
                contact: super::super::model::Contact::Mouse,
                shift: false,
            });
            panel.model.act(PanelAction::Press {
                control: "seqrecord",
                contact: super::super::model::Contact::Mouse,
                shift: false,
            });
            render(&mut panel, size, ppp, &[vec![]])
                .0
                .write_png(&dir.join(format!("{name}-recording.png")));
            for (state, presses) in [
                ("count-in", &["seqrecord", "play"][..]),
                ("playing", &["play"][..]),
            ] {
                let mut panel = Panel::new(DemoModel::with_drum_names());
                for control in ["seq"].iter().chain(presses) {
                    panel.model.act(PanelAction::Press {
                        control,
                        contact: super::super::model::Contact::Mouse,
                        shift: false,
                    });
                }
                render(&mut panel, size, ppp, &[vec![]])
                    .0
                    .write_png(&dir.join(format!("{name}-{state}.png")));
            }
        }
    }
}
