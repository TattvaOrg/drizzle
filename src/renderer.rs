use crate::config::{GlassIconMode, LiquidGlassParams, ThemeColors};
use crate::icons::IconImage;
use ab_glyph::{Font, FontArc, PxScale, ScaleFont};
use glow::HasContext;
use std::collections::HashMap;
use std::fs;
use std::process::Command;

const QUAD_VERT_SRC: &str = r#"#version 100
attribute vec2 a_pos;
attribute vec2 a_uv;
uniform vec2 u_viewport;
uniform vec4 u_rect;
varying vec2 v_uv;
varying vec2 v_local;

void main() {
    vec2 px = u_rect.xy + a_pos * u_rect.zw;
    vec2 ndc = (px / u_viewport) * 2.0 - 1.0;
    ndc.y = -ndc.y;
    gl_Position = vec4(ndc, 0.0, 1.0);
    v_uv = a_uv;
    v_local = a_pos * u_rect.zw;
}
"#;

const GLASS_FRAG_SRC: &str = r#"#version 100
precision mediump float;
varying vec2 v_uv;
varying vec2 v_local;

uniform highp vec2 u_viewport;
uniform highp vec4 u_rect;
uniform vec2 u_size;
uniform float u_radius;
uniform vec4 u_bg;
uniform vec4 u_bg_top;
uniform vec4 u_border_top;
uniform vec4 u_border_bottom;
uniform vec4 u_inner_glow;
uniform float u_shadow_alpha;
uniform float u_is_glass;
uniform float u_pad;
uniform sampler2D u_backdrop;
uniform float u_has_backdrop;
uniform float u_refraction;
uniform float u_dispersion;
uniform float u_frost;
uniform float u_tint;
uniform float u_rim;
uniform float u_is_vertical;
uniform vec2 u_pointer;
uniform float u_pointer_active;

float sd_round_box(vec2 p, vec2 b, float r) {
    vec2 q = abs(p) - b + vec2(r);
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}

vec2 sd_round_box_grad(vec2 p, vec2 b, float r) {
    float e = 1.0;
    float dx = sd_round_box(p + vec2(e, 0.0), b, r) - sd_round_box(p - vec2(e, 0.0), b, r);
    float dy = sd_round_box(p + vec2(0.0, e), b, r) - sd_round_box(p - vec2(0.0, e), b, r);
    vec2 g = vec2(dx, dy);
    float len = length(g);
    return len > 0.0001 ? g / len : vec2(0.0, 1.0);
}

vec3 sample_backdrop_blur(vec2 uv, vec2 spread) {
    vec3 acc = texture2D(u_backdrop, uv).rgb * 0.24;
    acc += texture2D(u_backdrop, clamp(uv + vec2( spread.x,  0.0), 0.002, 0.998)).rgb * 0.12;
    acc += texture2D(u_backdrop, clamp(uv + vec2(-spread.x,  0.0), 0.002, 0.998)).rgb * 0.12;
    acc += texture2D(u_backdrop, clamp(uv + vec2( 0.0,  spread.y), 0.002, 0.998)).rgb * 0.12;
    acc += texture2D(u_backdrop, clamp(uv + vec2( 0.0, -spread.y), 0.002, 0.998)).rgb * 0.12;
    acc += texture2D(u_backdrop, clamp(uv + vec2( spread.x,  spread.y) * 0.75, 0.002, 0.998)).rgb * 0.07;
    acc += texture2D(u_backdrop, clamp(uv + vec2(-spread.x,  spread.y) * 0.75, 0.002, 0.998)).rgb * 0.07;
    acc += texture2D(u_backdrop, clamp(uv + vec2( spread.x, -spread.y) * 0.75, 0.002, 0.998)).rgb * 0.07;
    acc += texture2D(u_backdrop, clamp(uv + vec2(-spread.x, -spread.y) * 0.75, 0.002, 0.998)).rgb * 0.07;
    return acc;
}

void main() {
    vec2 inner_size = u_size - vec2(u_pad * 2.0);
    vec2 center = u_size * 0.5;
    vec2 p = v_local - center;
    float d = sd_round_box(p, inner_size * 0.5, u_radius);

    // Soft ambient shadow outside the pill
    float shadow_d = sd_round_box(p - vec2(0.0, 5.0), inner_size * 0.5, u_radius);
    float shadow = exp(-max(shadow_d, 0.0) * 0.13) * u_shadow_alpha;

    // Anti-aliased pill mask
    float body_mask = smoothstep(0.75, -0.75, d);

    // Normalized coordinates inside the pill (0..1)
    float ny = clamp((v_local.y - u_pad) / max(inner_size.y, 1.0), 0.0, 1.0);
    float nx = clamp((v_local.x - u_pad) / max(inner_size.x, 1.0), 0.0, 1.0);

    vec4 base = mix(u_bg_top, u_bg, ny);

    if (u_is_glass > 0.5 && u_has_backdrop > 0.5) {
        vec2 bg_uv;
        vec2 uv_per_px;
        if (u_is_vertical > 0.5) {
            bg_uv = vec2(
                clamp(nx, 0.02, 0.98),
                clamp((u_rect.y + v_local.y) / max(u_viewport.y, 1.0), 0.002, 0.998)
            );
            uv_per_px = vec2(
                1.0 / max(inner_size.x, 1.0),
                1.0 / max(u_viewport.y, 1.0)
            );
        } else {
            bg_uv = vec2(
                clamp((u_rect.x + v_local.x) / max(u_viewport.x, 1.0), 0.002, 0.998),
                clamp(ny, 0.02, 0.98)
            );
            uv_per_px = vec2(
                1.0 / max(u_viewport.x, 1.0),
                1.0 / max(inner_size.y, 1.0)
            );
        }
        vec2 normal = sd_round_box_grad(p, inner_size * 0.5, u_radius);
        // Meniscus lens curve: subtle optical diffusion in center, strong refraction near curved perimeter
        float meniscus = smoothstep(-24.0, 0.0, d);
        float lens_curve = pow(meniscus, 1.55);

        if (u_is_glass > 1.5) {
            // Clean smooth blur with zero lens distortion or edge lights
            vec3 blurred = sample_backdrop_blur(bg_uv, vec2(10.0) * uv_per_px);
            base.rgb = mix(blurred, base.rgb, base.a);
            base.a = 0.94;
        } else {
            // macOS-style Liquid Glass: isotropic pixel-space lens refraction + chromatic dispersion + center frost
            float bend_px = lens_curve * (u_refraction * 14.0);
            float disp = u_dispersion * 0.22;
            vec2 offset_g = normal * bend_px * uv_per_px;
            vec2 uv_r = clamp(bg_uv - offset_g * (1.0 + disp), 0.002, 0.998);
            vec2 uv_g = clamp(bg_uv - offset_g, 0.002, 0.998);
            vec2 uv_b = clamp(bg_uv - offset_g * (1.0 - disp), 0.002, 0.998);

            vec3 refracted;
            refracted.r = texture2D(u_backdrop, uv_r).r;
            refracted.g = texture2D(u_backdrop, uv_g).g;
            refracted.b = texture2D(u_backdrop, uv_b).b;

            vec3 glass_rgb = refracted;
            if (u_frost > 0.01) {
                vec2 spread_uv = vec2(2.0 + u_frost * 10.0) * uv_per_px;
                vec3 center_soft = sample_backdrop_blur(uv_g, spread_uv);
                glass_rgb = mix(refracted, center_soft, clamp(u_frost * 0.85, 0.0, 0.85) * (1.0 - lens_curve * 0.65));
            }

            // Subtle vibrancy boost & adaptive luminance tinting (light vs dark backdrops)
            float luma = dot(glass_rgb, vec3(0.299, 0.587, 0.114));
            glass_rgb = clamp(mix(vec3(luma), glass_rgb, 1.16), 0.0, 1.0);
            float tint_scale = clamp(u_tint, 0.0, 1.0) * 1.4;
            float tint_alpha = clamp(mix(0.10, base.a, smoothstep(0.15, 0.85, luma)) * tint_scale, 0.0, 0.72);

            base.rgb = mix(glass_rgb, base.rgb, tint_alpha);
            base.a = 0.96;
        }
    }

    // 3D curved glass bevel & specular meniscus highlights (disabled on clean Blur when u_is_glass > 1.5)
    if (u_is_glass > 0.5 && u_is_glass < 1.5) {
        float bevel = smoothstep(-16.0, -0.5, d);
        // Soft curved top-edge specular sheen (stronger at rounded corners & upper arc)
        float upper_arc = pow(1.0 - ny, 2.0);
        float corner_boost = 0.55 + 0.45 * pow(abs(nx - 0.5) * 2.0, 1.8);
        float top_sheen = bevel * upper_arc * corner_boost * 0.28 * u_rim;
        base.rgb += vec3(top_sheen);

        // Subtle lower-edge internal bounce light
        float lower_arc = pow(ny, 3.0);
        float bottom_caustic = smoothstep(-7.0, -0.5, d) * lower_arc * 0.16 * u_rim;
        base.rgb += vec3(bottom_caustic);

        // Gentle center specular band
        float sheen = exp(-pow((ny - 0.14) * 5.0, 2.0)) * 0.07 * u_rim;
        float horiz = 1.0 - pow(abs(nx - 0.5) * 2.0, 2.2) * 0.5;
        base.rgb += vec3(sheen * horiz);

        if (u_inner_glow.a > 0.005) {
            float inner_caustic = smoothstep(-10.0, -0.5, d) * (1.0 - smoothstep(-0.5, 0.5, d));
            base.rgb = mix(base.rgb, u_inner_glow.rgb, inner_caustic * u_inner_glow.a * u_rim);
        }

        // Interactive cursor specular glint (tracks pointer across glass surface with 0 extra RAM)
        if (u_pointer_active > 0.5) {
            vec2 px_pos = u_rect.xy + v_local;
            float ptr_dist = length(px_pos - u_pointer);
            float glint = exp(-(ptr_dist * ptr_dist) / 4800.0);
            base.rgb += vec3(glint * (0.08 + bevel * 0.14) * u_rim);
        }
    }

    // Directional rim highlight (only drawn when border alpha > 0)
    float rim = smoothstep(-1.7, -0.5, d) * (1.0 - smoothstep(-0.2, 0.8, d));
    vec4 rim_col = mix(u_border_top, u_border_bottom, smoothstep(0.15, 0.85, ny));
    if (u_is_glass > 0.5 && rim_col.a > 0.01) {
        float edge_arc = smoothstep(0.0, 0.35, 1.0 - ny);
        rim_col.rgb = mix(rim_col.rgb, vec3(0.92, 0.96, 1.0), edge_arc * 0.25);
        if (u_is_glass < 1.5) {
            rim_col.a *= u_rim;
        }
    }

    vec4 body = vec4(base.rgb, base.a);
    body.rgb = mix(body.rgb, rim_col.rgb, rim * rim_col.a);
    body.a = max(body.a, rim * rim_col.a);

    vec4 out_col = mix(vec4(0.0, 0.0, 0.0, shadow), body, body_mask);
    gl_FragColor = out_col;
}
"#;

const TEX_FRAG_SRC: &str = r#"#version 100
precision mediump float;
varying vec2 v_uv;
varying vec2 v_local;
uniform sampler2D u_tex;
uniform vec4 u_tint;
uniform vec2 u_size;
uniform float u_glass_icon;

float sd_round_box(vec2 p, vec2 b, float r) {
    vec2 q = abs(p) - b + vec2(r);
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}

void main() {
    if (u_glass_icon < 0.5) {
        vec4 c = texture2D(u_tex, v_uv);
        gl_FragColor = vec4(c.rgb * u_tint.rgb, c.a * u_tint.a);
        return;
    }

    // Squircle glass tile SDF
    float r = min(u_size.x, u_size.y) * 0.22;
    float d = sd_round_box(v_local - u_size * 0.5, u_size * 0.5 - vec2(0.75), r);
    float tile_mask = smoothstep(0.75, -0.75, d);
    float rim = smoothstep(-1.5, -0.4, d) * (1.0 - smoothstep(-0.2, 0.7, d));
    float ny = clamp(v_uv.y, 0.0, 1.0);

    // Translucent glass squircle tile + crisp specular rim
    vec3 tile_rgb = mix(vec3(0.95, 0.96, 1.0), vec3(0.78, 0.80, 0.86), ny);
    float tile_alpha = mix(0.18, 0.09, ny);
    float rim_alpha = mix(0.46, 0.16, ny) * rim;

    // Sample slightly inset icon texture for monochrome silver/white glyph extraction
    vec2 icon_uv = (v_uv - 0.5) * 1.12 + 0.5;
    float in_bounds = step(0.0, icon_uv.x) * step(icon_uv.x, 1.0)
                    * step(0.0, icon_uv.y) * step(icon_uv.y, 1.0);
    vec2 clamped_uv = clamp(icon_uv, 0.002, 0.998);
    vec4 c = texture2D(u_tex, clamped_uv) * in_bounds;

    float luma = dot(c.rgb, vec3(0.299, 0.587, 0.114));
    float step_uv = 0.024;
    float l_r = dot(texture2D(u_tex, clamp(clamped_uv + vec2( step_uv, 0.0), 0.002, 0.998)).rgb, vec3(0.299, 0.587, 0.114));
    float l_l = dot(texture2D(u_tex, clamp(clamped_uv + vec2(-step_uv, 0.0), 0.002, 0.998)).rgb, vec3(0.299, 0.587, 0.114));
    float l_u = dot(texture2D(u_tex, clamp(clamped_uv + vec2(0.0,  step_uv), 0.002, 0.998)).rgb, vec3(0.299, 0.587, 0.114));
    float l_d = dot(texture2D(u_tex, clamp(clamped_uv + vec2(0.0, -step_uv), 0.002, 0.998)).rgb, vec3(0.299, 0.587, 0.114));
    float avg_luma = (l_r + l_l + l_u + l_d) * 0.25;
    float edge = clamp(abs(luma - avg_luma) * 3.2, 0.0, 1.0);

    float base_luma = (u_glass_icon > 1.5) ? (1.0 - luma) : luma;
    float glyph_strength = smoothstep(0.10, 0.90, base_luma * 0.85 + edge * 0.55);
    float glyph_alpha = c.a * clamp(glyph_strength * 0.94, 0.0, 0.95);
    vec3 glyph_rgb = vec3(0.93, 0.95, 0.98) * (0.82 + 0.18 * (1.0 - ny));

    vec3 out_rgb = mix(tile_rgb, glyph_rgb, glyph_alpha);
    float out_alpha = max(tile_alpha, glyph_alpha);
    out_rgb = mix(out_rgb, vec3(1.0), rim_alpha);
    out_alpha = max(out_alpha, rim_alpha);

    gl_FragColor = vec4(out_rgb * u_tint.rgb, out_alpha * tile_mask * u_tint.a);
}
"#;

const SOLID_FRAG_SRC: &str = r#"#version 100
precision mediump float;
varying vec2 v_local;
uniform vec2 u_size;
uniform float u_radius;
uniform vec4 u_color;

float sd_round_box(vec2 p, vec2 b, float r) {
    vec2 q = abs(p) - b + vec2(r);
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}

void main() {
    vec2 p = v_local - u_size * 0.5;
    float d = sd_round_box(p, u_size * 0.5, u_radius);
    float mask = smoothstep(0.75, -0.75, d);
    gl_FragColor = vec4(u_color.rgb, u_color.a * mask);
}
"#;

pub trait DockRenderer {
    fn begin_frame(&mut self, width: i32, height: i32);
    fn draw_glass_pill(
        &mut self,
        viewport: (f32, f32),
        rect: [f32; 4],
        radius: f32,
        pad: f32,
        colors: &ThemeColors,
        glass: &LiquidGlassParams,
        is_vertical: bool,
        pointer: Option<(f32, f32)>,
    );
    fn draw_solid_round_rect(
        &mut self,
        viewport: (f32, f32),
        rect: [f32; 4],
        radius: f32,
        color: [f32; 4],
    );
    fn draw_icon(
        &mut self,
        viewport: (f32, f32),
        rect: [f32; 4],
        key: &str,
        img: &IconImage,
        tint: [f32; 4],
        glass_mode: GlassIconMode,
    );
    fn measure_text(&mut self, text: &str, px_size: f32) -> (f32, f32);
    fn draw_text(
        &mut self,
        viewport: (f32, f32),
        text: &str,
        center_x: f32,
        center_y: f32,
        px_size: f32,
        color: [f32; 4],
        left_aligned: bool,
    ) -> (f32, f32);
}

pub struct TextTexture {
    pub tex: glow::Texture,
    pub width: f32,
    pub height: f32,
}

pub struct Renderer {
    gl: glow::Context,
    vbo: glow::Buffer,
    glass_prog: glow::Program,
    tex_prog: glow::Program,
    solid_prog: glow::Program,
    icon_textures: HashMap<String, glow::Texture>,
    text_textures: HashMap<String, TextTexture>,
    backdrop_tex: Option<glow::Texture>,
    has_backdrop: bool,
    font: Option<FontArc>,
}

impl Renderer {
    pub unsafe fn new(gl: glow::Context) -> Result<Self, String> {
        let glass_prog = compile_program(&gl, QUAD_VERT_SRC, GLASS_FRAG_SRC)?;
        let tex_prog = compile_program(&gl, QUAD_VERT_SRC, TEX_FRAG_SRC)?;
        let solid_prog = compile_program(&gl, QUAD_VERT_SRC, SOLID_FRAG_SRC)?;

        #[rustfmt::skip]
        let verts: [f32; 24] = [
            0.0, 0.0, 0.0, 0.0,
            1.0, 0.0, 1.0, 0.0,
            0.0, 1.0, 0.0, 1.0,
            0.0, 1.0, 0.0, 1.0,
            1.0, 0.0, 1.0, 0.0,
            1.0, 1.0, 1.0, 1.0,
        ];
        let vbo = gl.create_buffer().map_err(|e| format!("create_buffer: {e}"))?;
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        let bytes = std::slice::from_raw_parts(
            verts.as_ptr() as *const u8,
            verts.len() * std::mem::size_of::<f32>(),
        );
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STATIC_DRAW);

        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);

        let font = load_system_font();

        Ok(Self {
            gl,
            vbo,
            glass_prog,
            tex_prog,
            solid_prog,
            icon_textures: HashMap::new(),
            text_textures: HashMap::new(),
            backdrop_tex: None,
            has_backdrop: false,
            font,
        })
    }

    pub unsafe fn update_backdrop(&mut self, width: u32, height: u32, rgba: &[u8]) {
        if let Some(tex) = self.backdrop_tex {
            self.gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            self.gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA as i32,
                width as i32,
                height as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                Some(rgba),
            );
        } else {
            let tex = upload_rgba_texture(&self.gl, width, height, rgba);
            self.backdrop_tex = Some(tex);
        }
        self.has_backdrop = true;
    }

    pub fn has_backdrop(&self) -> bool {
        self.has_backdrop
    }

    pub unsafe fn clear_backdrop(&mut self) {
        if let Some(tex) = self.backdrop_tex.take() {
            self.gl.delete_texture(tex);
        }
        self.has_backdrop = false;
    }

    pub unsafe fn begin_frame(&self, width: i32, height: i32) {
        self.gl.viewport(0, 0, width, height);
        self.gl.clear_color(0.0, 0.0, 0.0, 0.0);
        self.gl.clear(glow::COLOR_BUFFER_BIT);
    }

    pub unsafe fn draw_glass_pill(
        &self,
        viewport: (f32, f32),
        rect: [f32; 4],
        radius: f32,
        pad: f32,
        colors: &ThemeColors,
        glass: &LiquidGlassParams,
        is_vertical: bool,
        pointer: Option<(f32, f32)>,
    ) {
        self.gl.use_program(Some(self.glass_prog));
        self.bind_quad(self.glass_prog);
        self.uniform_2f(self.glass_prog, "u_viewport", viewport.0, viewport.1);
        self.uniform_4f(self.glass_prog, "u_rect", rect);
        self.uniform_2f(self.glass_prog, "u_size", rect[2], rect[3]);
        self.uniform_1f(self.glass_prog, "u_radius", radius);
        self.uniform_1f(self.glass_prog, "u_pad", pad);
        self.uniform_4f(self.glass_prog, "u_bg", colors.bg);
        self.uniform_4f(self.glass_prog, "u_bg_top", colors.bg_top);
        self.uniform_4f(self.glass_prog, "u_border_top", colors.border_top);
        self.uniform_4f(self.glass_prog, "u_border_bottom", colors.border_bottom);
        self.uniform_4f(self.glass_prog, "u_inner_glow", colors.inner_glow);
        self.uniform_1f(self.glass_prog, "u_shadow_alpha", colors.shadow_alpha);
        self.uniform_1f(self.glass_prog, "u_is_glass", colors.is_glass);
        self.uniform_1f(self.glass_prog, "u_refraction", glass.refraction);
        self.uniform_1f(self.glass_prog, "u_dispersion", glass.dispersion);
        self.uniform_1f(self.glass_prog, "u_frost", glass.frost);
        self.uniform_1f(self.glass_prog, "u_tint", glass.tint);
        self.uniform_1f(self.glass_prog, "u_rim", glass.rim);
        self.uniform_1f(
            self.glass_prog,
            "u_is_vertical",
            if is_vertical { 1.0 } else { 0.0 },
        );
        if let Some((px, py)) = pointer {
            self.uniform_2f(self.glass_prog, "u_pointer", px, py);
            self.uniform_1f(self.glass_prog, "u_pointer_active", 1.0);
        } else {
            self.uniform_2f(self.glass_prog, "u_pointer", -1000.0, -1000.0);
            self.uniform_1f(self.glass_prog, "u_pointer_active", 0.0);
        }
        self.uniform_1f(
            self.glass_prog,
            "u_has_backdrop",
            if self.has_backdrop { 1.0 } else { 0.0 },
        );
        if let Some(tex) = self.backdrop_tex {
            self.gl.active_texture(glow::TEXTURE0);
            self.gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            if let Some(loc) = self.gl.get_uniform_location(self.glass_prog, "u_backdrop") {
                self.gl.uniform_1_i32(Some(&loc), 0);
            }
        }
        self.gl.draw_arrays(glow::TRIANGLES, 0, 6);
    }

    pub unsafe fn draw_solid_round_rect(
        &self,
        viewport: (f32, f32),
        rect: [f32; 4],
        radius: f32,
        color: [f32; 4],
    ) {
        self.gl.use_program(Some(self.solid_prog));
        self.bind_quad(self.solid_prog);
        self.uniform_2f(self.solid_prog, "u_viewport", viewport.0, viewport.1);
        self.uniform_4f(self.solid_prog, "u_rect", rect);
        self.uniform_2f(self.solid_prog, "u_size", rect[2], rect[3]);
        self.uniform_1f(self.solid_prog, "u_radius", radius);
        self.uniform_4f(self.solid_prog, "u_color", color);
        self.gl.draw_arrays(glow::TRIANGLES, 0, 6);
    }

    pub unsafe fn ensure_icon_texture(&mut self, key: &str, img: &IconImage) -> glow::Texture {
        if let Some(&tex) = self.icon_textures.get(key) {
            return tex;
        }
        let tex = upload_rgba_texture(&self.gl, img.width, img.height, &img.rgba);
        self.icon_textures.insert(key.to_string(), tex);
        tex
    }

    pub unsafe fn draw_texture(
        &self,
        viewport: (f32, f32),
        rect: [f32; 4],
        tex: glow::Texture,
        tint: [f32; 4],
    ) {
        self.draw_texture_inner(viewport, rect, tex, tint, 0.0);
    }

    pub unsafe fn draw_glass_icon(
        &self,
        viewport: (f32, f32),
        rect: [f32; 4],
        tex: glow::Texture,
        tint: [f32; 4],
        inverse: bool,
    ) {
        self.draw_texture_inner(
            viewport,
            rect,
            tex,
            tint,
            if inverse { 2.0 } else { 1.0 },
        );
    }

    unsafe fn draw_texture_inner(
        &self,
        viewport: (f32, f32),
        rect: [f32; 4],
        tex: glow::Texture,
        tint: [f32; 4],
        glass_icon_mode: f32,
    ) {
        self.gl.use_program(Some(self.tex_prog));
        self.bind_quad(self.tex_prog);
        self.uniform_2f(self.tex_prog, "u_viewport", viewport.0, viewport.1);
        self.uniform_4f(self.tex_prog, "u_rect", rect);
        self.uniform_2f(self.tex_prog, "u_size", rect[2], rect[3]);
        self.uniform_4f(self.tex_prog, "u_tint", tint);
        self.uniform_1f(self.tex_prog, "u_glass_icon", glass_icon_mode);
        self.gl.active_texture(glow::TEXTURE0);
        self.gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        if let Some(loc) = self.gl.get_uniform_location(self.tex_prog, "u_tex") {
            self.gl.uniform_1_i32(Some(&loc), 0);
        }
        self.gl.draw_arrays(glow::TRIANGLES, 0, 6);
    }

    pub unsafe fn draw_text(
        &mut self,
        viewport: (f32, f32),
        text: &str,
        center_x: f32,
        center_y: f32,
        px_size: f32,
        color: [f32; 4],
        left_aligned: bool,
    ) -> (f32, f32) {
        let key = format!("{text}@{px_size:.1}");
        if !self.text_textures.contains_key(&key) {
            if self.text_textures.len() >= 48 {
                for (_, old) in self.text_textures.drain() {
                    self.gl.delete_texture(old.tex);
                }
            }
            if let Some(tt) = self.rasterize_text(text, px_size) {
                self.text_textures.insert(key.clone(), tt);
            } else {
                return (0.0, 0.0);
            }
        }
        let Some(tt) = self.text_textures.get(&key) else {
            return (0.0, 0.0);
        };
        let x = if left_aligned {
            center_x
        } else {
            center_x - tt.width * 0.5
        };
        let y = center_y - tt.height * 0.5;
        let tex = tt.tex;
        let w = tt.width;
        let h = tt.height;
        self.draw_texture(viewport, [x, y, w, h], tex, color);
        (w, h)
    }

    pub fn measure_text(&self, text: &str, px_size: f32) -> (f32, f32) {
        let Some(font) = &self.font else {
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

    unsafe fn rasterize_text(&self, text: &str, px_size: f32) -> Option<TextTexture> {
        let font = self.font.as_ref()?;
        let scaled = font.as_scaled(PxScale::from(px_size));
        let (w_f, h_f) = self.measure_text(text, px_size);
        let w = (w_f as u32).max(2) + 4;
        let h = (h_f as u32).max(2) + 2;
        let mut rgba = vec![0u8; (w * h * 4) as usize];

        let ascent = scaled.ascent();
        let mut caret_x = 2.0f32;
        let mut prev = None;
        for ch in text.chars() {
            let gid = scaled.glyph_id(ch);
            if let Some(p) = prev {
                caret_x += scaled.kern(p, gid);
            }
            let glyph = gid.with_scale_and_position(
                PxScale::from(px_size),
                ab_glyph::point(caret_x, ascent + 1.0),
            );
            if let Some(outlined) = font.outline_glyph(glyph) {
                let bounds = outlined.px_bounds();
                outlined.draw(|gx, gy, cov| {
                    let px = bounds.min.x as i32 + gx as i32;
                    let py = bounds.min.y as i32 + gy as i32;
                    if px >= 0 && px < w as i32 && py >= 0 && py < h as i32 {
                        let idx = ((py as u32 * w + px as u32) * 4) as usize;
                        let a = (cov.clamp(0.0, 1.0) * 255.0) as u8;
                        rgba[idx] = 255;
                        rgba[idx + 1] = 255;
                        rgba[idx + 2] = 255;
                        rgba[idx + 3] = rgba[idx + 3].max(a);
                    }
                });
            }
            caret_x += scaled.h_advance(gid);
            prev = Some(gid);
        }

        let tex = upload_rgba_texture(&self.gl, w, h, &rgba);
        Some(TextTexture {
            tex,
            width: w as f32,
            height: h as f32,
        })
    }

    unsafe fn bind_quad(&self, prog: glow::Program) {
        self.gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
        let stride = (4 * std::mem::size_of::<f32>()) as i32;
        if let Some(pos_loc) = self.gl.get_attrib_location(prog, "a_pos") {
            self.gl.enable_vertex_attrib_array(pos_loc);
            self.gl
                .vertex_attrib_pointer_f32(pos_loc, 2, glow::FLOAT, false, stride, 0);
        }
        if let Some(uv_loc) = self.gl.get_attrib_location(prog, "a_uv") {
            self.gl.enable_vertex_attrib_array(uv_loc);
            self.gl.vertex_attrib_pointer_f32(
                uv_loc,
                2,
                glow::FLOAT,
                false,
                stride,
                (2 * std::mem::size_of::<f32>()) as i32,
            );
        }
    }

    unsafe fn uniform_1f(&self, prog: glow::Program, name: &str, v: f32) {
        if let Some(loc) = self.gl.get_uniform_location(prog, name) {
            self.gl.uniform_1_f32(Some(&loc), v);
        }
    }

    unsafe fn uniform_2f(&self, prog: glow::Program, name: &str, x: f32, y: f32) {
        if let Some(loc) = self.gl.get_uniform_location(prog, name) {
            self.gl.uniform_2_f32(Some(&loc), x, y);
        }
    }

    unsafe fn uniform_4f(&self, prog: glow::Program, name: &str, v: [f32; 4]) {
        if let Some(loc) = self.gl.get_uniform_location(prog, name) {
            self.gl.uniform_4_f32(Some(&loc), v[0], v[1], v[2], v[3]);
        }
    }
}

impl DockRenderer for Renderer {
    fn begin_frame(&mut self, width: i32, height: i32) {
        unsafe { Renderer::begin_frame(self, width, height) }
    }

    fn draw_glass_pill(
        &mut self,
        viewport: (f32, f32),
        rect: [f32; 4],
        radius: f32,
        pad: f32,
        colors: &ThemeColors,
        glass: &LiquidGlassParams,
        is_vertical: bool,
        pointer: Option<(f32, f32)>,
    ) {
        unsafe {
            Renderer::draw_glass_pill(
                self,
                viewport,
                rect,
                radius,
                pad,
                colors,
                glass,
                is_vertical,
                pointer,
            )
        }
    }

    fn draw_solid_round_rect(
        &mut self,
        viewport: (f32, f32),
        rect: [f32; 4],
        radius: f32,
        color: [f32; 4],
    ) {
        unsafe { Renderer::draw_solid_round_rect(self, viewport, rect, radius, color) }
    }

    fn draw_icon(
        &mut self,
        viewport: (f32, f32),
        rect: [f32; 4],
        key: &str,
        img: &IconImage,
        tint: [f32; 4],
        glass_mode: GlassIconMode,
    ) {
        unsafe {
            let tex = Renderer::ensure_icon_texture(self, key, img);
            match glass_mode {
                GlassIconMode::Off => Renderer::draw_texture(self, viewport, rect, tex, tint),
                GlassIconMode::Normal => {
                    Renderer::draw_glass_icon(self, viewport, rect, tex, tint, false)
                }
                GlassIconMode::Inverse => {
                    Renderer::draw_glass_icon(self, viewport, rect, tex, tint, true)
                }
            }
        }
    }

    fn measure_text(&mut self, text: &str, px_size: f32) -> (f32, f32) {
        Renderer::measure_text(self, text, px_size)
    }

    fn draw_text(
        &mut self,
        viewport: (f32, f32),
        text: &str,
        center_x: f32,
        center_y: f32,
        px_size: f32,
        color: [f32; 4],
        left_aligned: bool,
    ) -> (f32, f32) {
        unsafe {
            Renderer::draw_text(
                self,
                viewport,
                text,
                center_x,
                center_y,
                px_size,
                color,
                left_aligned,
            )
        }
    }
}

unsafe fn upload_rgba_texture(gl: &glow::Context, w: u32, h: u32, rgba: &[u8]) -> glow::Texture {
    let tex = gl.create_texture().expect("create_texture");
    gl.bind_texture(glow::TEXTURE_2D, Some(tex));
    gl.tex_parameter_i32(
        glow::TEXTURE_2D,
        glow::TEXTURE_MIN_FILTER,
        glow::LINEAR as i32,
    );
    gl.tex_parameter_i32(
        glow::TEXTURE_2D,
        glow::TEXTURE_MAG_FILTER,
        glow::LINEAR as i32,
    );
    gl.tex_parameter_i32(
        glow::TEXTURE_2D,
        glow::TEXTURE_WRAP_S,
        glow::CLAMP_TO_EDGE as i32,
    );
    gl.tex_parameter_i32(
        glow::TEXTURE_2D,
        glow::TEXTURE_WRAP_T,
        glow::CLAMP_TO_EDGE as i32,
    );
    gl.tex_image_2d(
        glow::TEXTURE_2D,
        0,
        glow::RGBA as i32,
        w as i32,
        h as i32,
        0,
        glow::RGBA,
        glow::UNSIGNED_BYTE,
        Some(rgba),
    );
    tex
}

unsafe fn compile_program(
    gl: &glow::Context,
    vert_src: &str,
    frag_src: &str,
) -> Result<glow::Program, String> {
    let prog = gl.create_program()?;
    let vs = gl.create_shader(glow::VERTEX_SHADER)?;
    gl.shader_source(vs, vert_src);
    gl.compile_shader(vs);
    if !gl.get_shader_compile_status(vs) {
        return Err(format!("vertex shader error: {}", gl.get_shader_info_log(vs)));
    }

    let fs = gl.create_shader(glow::FRAGMENT_SHADER)?;
    gl.shader_source(fs, frag_src);
    gl.compile_shader(fs);
    if !gl.get_shader_compile_status(fs) {
        return Err(format!(
            "fragment shader error: {}",
            gl.get_shader_info_log(fs)
        ));
    }

    gl.attach_shader(prog, vs);
    gl.attach_shader(prog, fs);
    gl.link_program(prog);
    if !gl.get_program_link_status(prog) {
        return Err(format!(
            "program link error: {}",
            gl.get_program_info_log(prog)
        ));
    }
    gl.delete_shader(vs);
    gl.delete_shader(fs);
    Ok(prog)
}

pub(crate) fn load_system_font() -> Option<FontArc> {
    if let Ok(output) = Command::new("fc-match")
        .args(["-f", "%{file}\n", "sans-serif"])
        .output()
    {
        if output.status.success() {
            let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if let Ok(bytes) = fs::read(&path) {
                if let Ok(font) = FontArc::try_from_vec(bytes) {
                    return Some(font);
                }
            }
        }
    }
    for candidate in [
        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/liberation/LiberationSans-Regular.ttf",
    ] {
        if let Ok(bytes) = fs::read(candidate) {
            if let Ok(font) = FontArc::try_from_vec(bytes) {
                return Some(font);
            }
        }
    }
    None
}
