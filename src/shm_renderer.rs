use crate::config::{GlassIconMode, LiquidGlassParams, ThemeColors};
use crate::icons::IconImage;
use crate::renderer::{load_system_font, DockRenderer};
use ab_glyph::{Font, FontArc, PxScale, ScaleFont};
use std::collections::HashMap;
use tiny_skia::{
    Color, FillRule, FilterQuality, GradientStop, LinearGradient, Paint, Path, PathBuilder,
    Pixmap, PixmapPaint, Point, SpreadMode, Stroke, Transform,
};

pub struct ShmRenderer {
    pixmap: Option<Pixmap>,
    icon_cache: HashMap<String, Pixmap>,
    font: Option<FontArc>,
    font_attempted: bool,
}

impl ShmRenderer {
    pub fn new() -> Self {
        Self {
            pixmap: None,
            icon_cache: HashMap::new(),
            font: None,
            font_attempted: false,
        }
    }

    fn ensure_font(&mut self) -> Option<&FontArc> {
        if !self.font_attempted {
            self.font_attempted = true;
            self.font = load_system_font();
        }
        self.font.as_ref()
    }

    pub fn pixmap_size(&self) -> (u32, u32) {
        self.pixmap
            .as_ref()
            .map(|p| (p.width(), p.height()))
            .unwrap_or((0, 0))
    }

    /// Copy premultiplied RGBA pixmap into a `wl_shm::Format::Argb8888` buffer (BGRA little-endian).
    pub fn copy_to_argb8888(&self, dst: &mut [u8], stride: usize) {
        let Some(pm) = &self.pixmap else { return };
        let w = pm.width() as usize;
        let h = pm.height() as usize;
        let src = pm.data();
        let row_bytes = w * 4;
        for y in 0..h {
            let s_row = &src[y * row_bytes..(y + 1) * row_bytes];
            let d_off = y * stride;
            if d_off + row_bytes > dst.len() {
                break;
            }
            let d_row = &mut dst[d_off..d_off + row_bytes];
            for (s, d) in s_row.chunks_exact(4).zip(d_row.chunks_exact_mut(4)) {
                d[0] = s[2];
                d[1] = s[1];
                d[2] = s[0];
                d[3] = s[3];
            }
        }
    }
}

impl DockRenderer for ShmRenderer {
    fn begin_frame(&mut self, width: i32, height: i32) {
        let w = width.max(1) as u32;
        let h = height.max(1) as u32;
        let recreate = self
            .pixmap
            .as_ref()
            .is_none_or(|p| p.width() != w || p.height() != h);
        if recreate {
            self.pixmap = Pixmap::new(w, h);
        } else if let Some(pm) = &mut self.pixmap {
            pm.fill(Color::TRANSPARENT);
        }
    }

    fn draw_glass_pill(
        &mut self,
        _viewport: (f32, f32),
        rect: [f32; 4],
        radius: f32,
        _pad: f32,
        colors: &ThemeColors,
        _glass: &LiquidGlassParams,
        _is_vertical: bool,
        _pointer: Option<(f32, f32)>,
    ) {
        let Some(pm) = &mut self.pixmap else { return };
        let Some(path) = rounded_rect_path(rect[0], rect[1], rect[2], rect[3], radius) else {
            return;
        };

        // Fill pill background (subtle vertical gradient between bg_top and bg)
        if colors.bg[3] > 0.001 || colors.bg_top[3] > 0.001 {
            let top_c = color_from_f32(colors.bg_top);
            let bot_c = color_from_f32(colors.bg);
            let mut paint = Paint {
                anti_alias: true,
                ..Default::default()
            };
            if let Some(grad) = LinearGradient::new(
                Point::from_xy(rect[0], rect[1]),
                Point::from_xy(rect[0], rect[1] + rect[3]),
                vec![
                    GradientStop::new(0.0, top_c),
                    GradientStop::new(1.0, bot_c),
                ],
                SpreadMode::Pad,
                Transform::identity(),
            ) {
                paint.shader = grad;
            } else {
                paint.set_color(bot_c);
            }
            pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
        }

        // Subtle rim border
        let border_a = colors.border_top[3].max(colors.border_bottom[3]);
        if border_a > 0.01 {
            let mut stroke_paint = Paint {
                anti_alias: true,
                ..Default::default()
            };
            let bc = if colors.border_top[3] >= colors.border_bottom[3] {
                colors.border_top
            } else {
                colors.border_bottom
            };
            stroke_paint.set_color(color_from_f32(bc));
            let stroke = Stroke {
                width: 1.0,
                ..Default::default()
            };
            pm.stroke_path(&path, &stroke_paint, &stroke, Transform::identity(), None);
        }
    }

    fn draw_solid_round_rect(
        &mut self,
        _viewport: (f32, f32),
        rect: [f32; 4],
        radius: f32,
        color: [f32; 4],
    ) {
        if color[3] <= 0.001 {
            return;
        }
        let Some(pm) = &mut self.pixmap else { return };
        let Some(path) = rounded_rect_path(rect[0], rect[1], rect[2], rect[3], radius) else {
            return;
        };
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color(color_from_f32(color));
        pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }

    fn draw_icon(
        &mut self,
        _viewport: (f32, f32),
        rect: [f32; 4],
        key: &str,
        img: &IconImage,
        tint: [f32; 4],
        _glass_mode: GlassIconMode,
    ) {
        if tint[3] <= 0.001 || rect[2] <= 0.5 || rect[3] <= 0.5 {
            return;
        }
        if !self.icon_cache.contains_key(key) {
            if self.icon_cache.len() >= 64 {
                self.icon_cache.clear();
            }
            if let Some(icon_pm) = premul_pixmap_from_rgba(img) {
                self.icon_cache.insert(key.to_string(), icon_pm);
            } else {
                return;
            }
        }
        let Some(icon_pm) = self.icon_cache.get(key) else {
            return;
        };
        let Some(pm) = &mut self.pixmap else { return };
        let sx = rect[2] / icon_pm.width().max(1) as f32;
        let sy = rect[3] / icon_pm.height().max(1) as f32;
        let transform = Transform::from_scale(sx, sy).post_translate(rect[0], rect[1]);
        let paint = PixmapPaint {
            opacity: tint[3].clamp(0.0, 1.0),
            quality: FilterQuality::Bilinear,
            ..Default::default()
        };
        pm.draw_pixmap(0, 0, icon_pm.as_ref(), &paint, transform, None);
    }

    fn measure_text(&mut self, text: &str, px_size: f32) -> (f32, f32) {
        let Some(font) = self.ensure_font() else {
            return (text.len() as f32 * px_size * 0.55, px_size);
        };
        let scaled = font.as_scaled(PxScale::from(px_size));
        let mut width = 0.0f32;
        let mut prev = None;
        for ch in text.chars() {
            let gid = scaled.glyph_id(ch);
            if let Some(p) = prev {
                width += scaled.kern(p, gid);
            }
            width += scaled.h_advance(gid);
            prev = Some(gid);
        }
        (width.ceil().max(1.0), (scaled.height() + 4.0).ceil())
    }

    fn draw_text(
        &mut self,
        _viewport: (f32, f32),
        text: &str,
        center_x: f32,
        center_y: f32,
        px_size: f32,
        color: [f32; 4],
        left_aligned: bool,
    ) -> (f32, f32) {
        let (tw, th) = self.measure_text(text, px_size);
        let Some(font) = self.font.clone() else {
            return (tw, th);
        };
        let Some(pm) = &mut self.pixmap else {
            return (tw, th);
        };
        let scaled = font.as_scaled(PxScale::from(px_size));
        let start_x = if left_aligned {
            center_x
        } else {
            center_x - tw * 0.5
        };
        let start_y = center_y - th * 0.5 + scaled.ascent() + 1.0;

        let pm_w = pm.width() as i32;
        let pm_h = pm.height() as i32;
        let dst = pm.data_mut();
        let cr = (color[0].clamp(0.0, 1.0) * 255.0) as f32;
        let cg = (color[1].clamp(0.0, 1.0) * 255.0) as f32;
        let cb = (color[2].clamp(0.0, 1.0) * 255.0) as f32;
        let ca = color[3].clamp(0.0, 1.0);

        let mut caret_x = start_x;
        let mut prev = None;
        for ch in text.chars() {
            let gid = scaled.glyph_id(ch);
            if let Some(p) = prev {
                caret_x += scaled.kern(p, gid);
            }
            let glyph = gid.with_scale_and_position(
                PxScale::from(px_size),
                ab_glyph::point(caret_x, start_y),
            );
            if let Some(outlined) = font.outline_glyph(glyph) {
                let bounds = outlined.px_bounds();
                outlined.draw(|gx, gy, cov| {
                    let px = bounds.min.x as i32 + gx as i32;
                    let py = bounds.min.y as i32 + gy as i32;
                    if px >= 0 && px < pm_w && py >= 0 && py < pm_h {
                        let a = cov.clamp(0.0, 1.0) * ca;
                        if a <= 0.001 {
                            return;
                        }
                        let idx = ((py as usize * pm_w as usize) + px as usize) * 4;
                        let inv = 1.0 - a;
                        dst[idx] = ((cr * a + dst[idx] as f32 * inv).min(255.0)) as u8;
                        dst[idx + 1] = ((cg * a + dst[idx + 1] as f32 * inv).min(255.0)) as u8;
                        dst[idx + 2] = ((cb * a + dst[idx + 2] as f32 * inv).min(255.0)) as u8;
                        dst[idx + 3] = ((255.0 * a + dst[idx + 3] as f32 * inv).min(255.0)) as u8;
                    }
                });
            }
            caret_x += scaled.h_advance(gid);
            prev = Some(gid);
        }

        (tw, th)
    }
}

fn color_from_f32(c: [f32; 4]) -> Color {
    Color::from_rgba(
        c[0].clamp(0.0, 1.0),
        c[1].clamp(0.0, 1.0),
        c[2].clamp(0.0, 1.0),
        c[3].clamp(0.0, 1.0),
    )
    .unwrap_or(Color::TRANSPARENT)
}

fn premul_pixmap_from_rgba(img: &IconImage) -> Option<Pixmap> {
    let mut pm = Pixmap::new(img.width, img.height)?;
    let dst = pm.data_mut();
    for (s, d) in img.rgba.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
        let a = s[3] as f32 / 255.0;
        d[0] = ((s[0] as f32 * a).round().min(255.0)) as u8;
        d[1] = ((s[1] as f32 * a).round().min(255.0)) as u8;
        d[2] = ((s[2] as f32 * a).round().min(255.0)) as u8;
        d[3] = s[3];
    }
    Some(pm)
}

fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let r = r.clamp(0.0, (w * 0.5).min(h * 0.5));
    let k = r * 0.55228475;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    if r > 0.0 {
        pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    }
    pb.line_to(x + w, y + h - r);
    if r > 0.0 {
        pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    }
    pb.line_to(x + r, y + h);
    if r > 0.0 {
        pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    }
    pb.line_to(x, y + r);
    if r > 0.0 {
        pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    }
    pb.close();
    pb.finish()
}
