use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use tiny_skia::{Pixmap, Transform};

const ICON_RASTER_SIZE: u32 = 128;

pub struct IconImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

pub const DRIZZLE_APP_ICON_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><defs><linearGradient id="tile" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#f8fbff"/><stop offset="55%" stop-color="#e5f0ff"/><stop offset="100%" stop-color="#cddff8"/></linearGradient><linearGradient id="sky" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#7dd3fc"/><stop offset="50%" stop-color="#38bdf8"/><stop offset="100%" stop-color="#0284c7"/></linearGradient><linearGradient id="mid" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#2563eb"/><stop offset="100%" stop-color="#1d4ed8"/></linearGradient><linearGradient id="navy" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#1e3a8a"/><stop offset="100%" stop-color="#0f172a"/></linearGradient><clipPath id="dclip"><path d="M 19 14 L 31 14 C 44 14 50 22 50 32 C 50 42 44 50 31 50 L 19 50 Q 15 50 15 46 L 15 18 Q 15 14 19 14 Z"/></clipPath></defs><rect x="3" y="3" width="58" height="58" rx="15" fill="url(#tile)" stroke="#ffffff" stroke-opacity="0.9" stroke-width="1.5"/><rect x="4.5" y="4.5" width="55" height="55" rx="13.5" fill="none" stroke="#93c5fd" stroke-opacity="0.32" stroke-width="1"/><g clip-path="url(#dclip)"><rect x="14" y="13" width="38" height="38" fill="url(#sky)"/><path d="M 14 31 C 21 24, 29 28, 36 35 C 41 40, 47 41, 52 36 L 52 52 L 14 52 Z" fill="url(#mid)"/><path d="M 14 39 C 20 32, 26 37, 33 44 C 39 49, 46 50, 52 43 L 52 52 L 14 52 Z" fill="url(#navy)"/></g></svg>"##;

pub struct IconLoader {
    search_roots: Vec<PathBuf>,
    themes: Vec<String>,
    cache: HashMap<String, PathBuf>,
}

impl IconLoader {
    pub fn new() -> Self {
        let mut themes = Vec::new();
        if let Some(theme) = detect_gtk_icon_theme() {
            themes.push(theme);
        }
        for fallback in ["Papirus", "Adwaita", "breeze", "hicolor"] {
            if !themes.iter().any(|t| t.eq_ignore_ascii_case(fallback)) {
                themes.push(fallback.to_string());
            }
        }

        let mut search_roots = Vec::new();
        if let Some(data_home) = dirs::data_dir() {
            search_roots.push(data_home.join("icons"));
        }
        if let Some(home) = dirs::home_dir() {
            search_roots.push(home.join(".icons"));
        }
        if let Ok(xdg_data_dirs) = env::var("XDG_DATA_DIRS") {
            for part in xdg_data_dirs.split(':') {
                if !part.is_empty() {
                    search_roots.push(PathBuf::from(part).join("icons"));
                }
            }
        } else {
            search_roots.push(PathBuf::from("/usr/local/share/icons"));
            search_roots.push(PathBuf::from("/usr/share/icons"));
        }

        Self {
            search_roots,
            themes,
            cache: HashMap::new(),
        }
    }

    pub fn load_icon(&mut self, icon_name: Option<&str>, app_id: &str) -> IconImage {
        self.load_icon_sized(icon_name, app_id, ICON_RASTER_SIZE)
    }

    pub fn load_icon_sized(
        &mut self,
        icon_name: Option<&str>,
        app_id: &str,
        raster_size: u32,
    ) -> IconImage {
        let raster_size = raster_size.clamp(32, 256);
        if app_id.eq_ignore_ascii_case("org.tattva.drizzle.Settings")
            || app_id.eq_ignore_ascii_case("drizzle-settings")
            || app_id.eq_ignore_ascii_case("drizzle")
            || icon_name.is_some_and(|n| n.eq_ignore_ascii_case("drizzle"))
        {
            if let Some(img) = decode_svg_bytes(DRIZZLE_APP_ICON_SVG.as_bytes(), raster_size) {
                return img;
            }
        }

        let candidates: Vec<&str> = match icon_name {
            Some(name) if !name.is_empty() => vec![name, app_id],
            _ => vec![app_id],
        };

        for candidate in candidates {
            if let Some(path) = self.find_icon_path(candidate) {
                if let Some(img) = decode_icon_file(&path, raster_size) {
                    return img;
                }
            }
        }

        fallback_squircle_icon(app_id)
    }

    fn find_icon_path(&mut self, name: &str) -> Option<PathBuf> {
        let direct = Path::new(name);
        if direct.is_absolute() && direct.is_file() {
            return Some(direct.to_path_buf());
        }
        if let Some(cached) = self.cache.get(name) {
            return Some(cached.clone());
        }

        let sizes = ["scalable", "256x256", "128x128", "96x96", "64x64", "48x48", "32x32"];
        let exts = ["svg", "png"];

        for theme in &self.themes {
            for root in &self.search_roots {
                let theme_dir = root.join(theme);
                if !theme_dir.is_dir() {
                    continue;
                }
                for size in sizes {
                    for cat in ["apps", "places", "devices", "categories"] {
                        let base = theme_dir.join(size).join(cat);
                        if !base.is_dir() {
                            continue;
                        }
                        for ext in exts {
                            let p = base.join(format!("{name}.{ext}"));
                            if p.is_file() {
                                self.cache.insert(name.to_string(), p.clone());
                                return Some(p);
                            }
                        }
                    }
                    // Also handle theme/apps/scalable style (e.g. Papirus/64x64/apps)
                    let alt = theme_dir.join("apps").join(size);
                    if alt.is_dir() {
                        for ext in exts {
                            let p = alt.join(format!("{name}.{ext}"));
                            if p.is_file() {
                                self.cache.insert(name.to_string(), p.clone());
                                return Some(p);
                            }
                        }
                    }
                }
            }
        }

        // Check /usr/share/pixmaps
        let pixmaps = Path::new("/usr/share/pixmaps");
        for ext in exts {
            let p = pixmaps.join(format!("{name}.{ext}"));
            if p.is_file() {
                self.cache.insert(name.to_string(), p.clone());
                return Some(p);
            }
        }

        None
    }
}

fn detect_gtk_icon_theme() -> Option<String> {
    let config_dir = dirs::config_dir()?;
    for sub in ["gtk-4.0/settings.ini", "gtk-3.0/settings.ini"] {
        let p = config_dir.join(sub);
        if let Ok(text) = fs::read_to_string(p) {
            for line in text.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    if k.trim() == "gtk-icon-theme-name" {
                        let theme = v.trim().trim_matches('"').to_string();
                        if !theme.is_empty() {
                            return Some(theme);
                        }
                    }
                }
            }
        }
    }
    None
}

fn decode_icon_file(path: &Path, raster_size: u32) -> Option<IconImage> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())?;
    match ext.as_str() {
        "svg" | "svgz" => decode_svg(path, raster_size),
        "png" => decode_png(path, raster_size),
        _ => None,
    }
}

fn decode_svg(path: &Path, raster_size: u32) -> Option<IconImage> {
    let data = fs::read(path).ok()?;
    decode_svg_bytes(&data, raster_size)
}

fn decode_svg_bytes(data: &[u8], raster_size: u32) -> Option<IconImage> {
    let opt = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(data, &opt).ok()?;
    let size = tree.size();
    let mut pixmap = Pixmap::new(raster_size, raster_size)?;
    let sx = raster_size as f32 / size.width().max(1.0);
    let sy = raster_size as f32 / size.height().max(1.0);
    let scale = sx.min(sy);
    let tx = (raster_size as f32 - size.width() * scale) * 0.5;
    let ty = (raster_size as f32 - size.height() * scale) * 0.5;
    let transform = Transform::from_scale(scale, scale).post_translate(tx, ty);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    // Convert premultiplied RGBA from tiny-skia to straight RGBA for clean GL blending
    let mut rgba = pixmap.take();
    for px in rgba.chunks_exact_mut(4) {
        let a = px[3] as f32 / 255.0;
        if a > 0.001 && px[3] < 255 {
            px[0] = ((px[0] as f32 / a).min(255.0)) as u8;
            px[1] = ((px[1] as f32 / a).min(255.0)) as u8;
            px[2] = ((px[2] as f32 / a).min(255.0)) as u8;
        }
    }

    Some(IconImage {
        width: raster_size,
        height: raster_size,
        rgba,
    })
}

fn decode_png(path: &Path, max_size: u32) -> Option<IconImage> {
    let file = fs::File::open(path).ok()?;
    let mut decoder = png::Decoder::new(file);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let bytes = &buf[..info.buffer_size()];

    let rgba = match info.color_type {
        png::ColorType::Rgba => bytes.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for rgb in bytes.chunks_exact(3) {
                out.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for ga in bytes.chunks_exact(2) {
                out.extend_from_slice(&[ga[0], ga[0], ga[0], ga[1]]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for &g in bytes {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        png::ColorType::Indexed => return None,
    };

    if info.width > max_size || info.height > max_size {
        if let Some(src_pm) =
            tiny_skia::Pixmap::from_vec(rgba.clone(), tiny_skia::IntSize::from_wh(info.width, info.height)?)
        {
            let mut dst = Pixmap::new(max_size, max_size)?;
            let sx = max_size as f32 / info.width as f32;
            let sy = max_size as f32 / info.height as f32;
            let scale = sx.min(sy);
            let tx = (max_size as f32 - info.width as f32 * scale) * 0.5;
            let ty = (max_size as f32 - info.height as f32 * scale) * 0.5;
            dst.draw_pixmap(
                0,
                0,
                src_pm.as_ref(),
                &tiny_skia::PixmapPaint {
                    quality: tiny_skia::FilterQuality::Bilinear,
                    ..Default::default()
                },
                Transform::from_scale(scale, scale).post_translate(tx, ty),
                None,
            );
            return Some(IconImage {
                width: max_size,
                height: max_size,
                rgba: dst.take(),
            });
        }
    }

    Some(IconImage {
        width: info.width,
        height: info.height,
        rgba,
    })
}

fn fallback_squircle_icon(app_id: &str) -> IconImage {
    let size = 96u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let mut hash: u32 = 2166136261;
    for b in app_id.as_bytes() {
        hash = hash.wrapping_mul(16777619) ^ (*b as u32);
    }
    let r_base = 80 + ((hash & 0x7F) as u8);
    let g_base = 100 + (((hash >> 8) & 0x7F) as u8);
    let b_base = 140 + (((hash >> 16) & 0x6F) as u8);

    let half = size as f32 * 0.5;
    let radius = size as f32 * 0.22;
    let box_half = half - 6.0 - radius;

    for y in 0..size {
        for x in 0..size {
            let px = x as f32 + 0.5 - half;
            let py = y as f32 + 0.5 - half;
            let qx = px.abs() - box_half;
            let qy = py.abs() - box_half;
            let dist = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - radius;
            let alpha = (0.5 - dist).clamp(0.0, 1.0);
            if alpha > 0.0 {
                let shade = 1.0 - (y as f32 / size as f32) * 0.25;
                let idx = ((y * size + x) * 4) as usize;
                rgba[idx] = ((r_base as f32) * shade) as u8;
                rgba[idx + 1] = ((g_base as f32) * shade) as u8;
                rgba[idx + 2] = ((b_base as f32) * shade) as u8;
                rgba[idx + 3] = (alpha * 255.0) as u8;
            }
        }
    }

    IconImage {
        width: size,
        height: size,
        rgba,
    }
}
