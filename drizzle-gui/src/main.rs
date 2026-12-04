use drizzle::cli;
use drizzle::config::{
    parse_hex_color, AppletKind, BarAlignment, BarConfig, BarFilter, Config, DockPosition,
    GlassIconMode, LiquidGlassParams, ThemePreset, VisibilityMode, WindowGroupingMode,
};
use drizzle::ipc::{self, IpcCommand};
use adw::prelude::*;
use gtk4::gdk;
use gtk4::glib;
use gtk4::Orientation;
use libadwaita as adw;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use tiny_skia::{Pixmap, Transform};

const APP_ID: &str = "org.tattva.drizzle.Settings";

const SVG_APPEARANCE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000000" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="14" rx="4"/><path d="M7 14h10"/><circle cx="8.5" cy="10" r="1.4"/><circle cx="12" cy="10" r="1.4"/><circle cx="15.5" cy="10" r="1.4"/></svg>"##;
const SVG_LAYOUT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000000" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="16" rx="3"/><rect x="7" y="15" width="10" height="2.5" rx="1.25" fill="#000000" stroke="none"/></svg>"##;
const SVG_MOTION: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000000" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 17c3-7 5-10 8-10s5 3 8 10"/><circle cx="12" cy="7" r="2" fill="#000000" stroke="none"/></svg>"##;
const SVG_SYSTEM: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000000" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M12 2v3m0 14v3M4.93 4.93l2.12 2.12m9.9 9.9l2.12 2.12M2 12h3m14 0h3M4.93 19.07l2.12-2.12m9.9-9.9l2.12-2.12"/></svg>"##;
const SVG_APPLETS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000000" stroke-width="1.8" stroke-linejoin="round"><rect x="3" y="3" width="7.5" height="7.5" rx="2"/><rect x="13.5" y="3" width="7.5" height="7.5" rx="2"/><rect x="3" y="13.5" width="7.5" height="7.5" rx="2"/><rect x="13.5" y="13.5" width="7.5" height="7.5" rx="2"/></svg>"##;
const SVG_PENCIL: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 20h9"/><path d="M16.5 3.5a2.12 2.12 0 0 1 3 3L7 19l-4 1 1-4Z"/></svg>"##;
const SVG_TRASH: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6h18"/><path d="M8 6V4h8v2"/><path d="M19 6l-1 14H6L5 6"/></svg>"##;
const SVG_REMOVE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>"##;
const SVG_ADD: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg>"##;

fn theme_preview_svg(preset: ThemePreset) -> &'static str {
    match preset {
        ThemePreset::Liquid => r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 36"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#3b82f6"/><stop offset="100%" stop-color="#8b5cf6"/></linearGradient></defs><rect width="64" height="36" rx="8" fill="url(#g)"/><rect x="8" y="16" width="48" height="14" rx="7" fill="#ffffff" fill-opacity="0.22" stroke="#ffffff" stroke-opacity="0.7" stroke-width="1"/><circle cx="20" cy="23" r="3.5" fill="#ffffff" fill-opacity="0.9"/><circle cx="32" cy="23" r="3.5" fill="#ffffff" fill-opacity="0.9"/><circle cx="44" cy="23" r="3.5" fill="#ffffff" fill-opacity="0.9"/></svg>"##,
        ThemePreset::LiquidGlass => r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 36"><defs><linearGradient id="lg" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#38bdf8"/><stop offset="50%" stop-color="#818cf8"/><stop offset="100%" stop-color="#c084fc"/></linearGradient></defs><rect width="64" height="36" rx="8" fill="url(#lg)"/><rect x="8" y="16" width="48" height="14" rx="7" fill="#ffffff" fill-opacity="0.28" stroke="#ffffff" stroke-opacity="0.85" stroke-width="1.2"/><circle cx="20" cy="23" r="3.5" fill="#ffffff" fill-opacity="0.92"/><circle cx="32" cy="23" r="3.5" fill="#ffffff" fill-opacity="0.92"/><circle cx="44" cy="23" r="3.5" fill="#ffffff" fill-opacity="0.92"/></svg>"##,
        ThemePreset::Blur => r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 36"><rect width="64" height="36" rx="8" fill="#334155"/><rect x="8" y="16" width="48" height="14" rx="7" fill="#181b20" fill-opacity="0.72"/><circle cx="20" cy="23" r="3.5" fill="#cbd5e1"/><circle cx="32" cy="23" r="3.5" fill="#cbd5e1"/><circle cx="44" cy="23" r="3.5" fill="#cbd5e1"/></svg>"##,
        ThemePreset::Transparent => r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 36"><rect width="64" height="36" rx="8" fill="#475569" fill-opacity="0.25"/><rect x="8" y="16" width="48" height="14" rx="7" fill="none" stroke="#94a3b8" stroke-dasharray="3 2" stroke-width="1"/><circle cx="20" cy="23" r="3.5" fill="#60a5fa"/><circle cx="32" cy="23" r="3.5" fill="#34d399"/><circle cx="44" cy="23" r="3.5" fill="#f472b6"/></svg>"##,
        ThemePreset::TotalDark => r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 36"><rect width="64" height="36" rx="8" fill="#09090b"/><rect x="8" y="16" width="48" height="14" rx="7" fill="#18181b" stroke="#3f3f46" stroke-width="1"/><circle cx="20" cy="23" r="3.5" fill="#e4e4e7"/><circle cx="32" cy="23" r="3.5" fill="#e4e4e7"/><circle cx="44" cy="23" r="3.5" fill="#e4e4e7"/></svg>"##,
        ThemePreset::TotalLight => r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 36"><rect width="64" height="36" rx="8" fill="#e2e8f0"/><rect x="8" y="16" width="48" height="14" rx="7" fill="#ffffff" stroke="#cbd5e1" stroke-width="1"/><circle cx="20" cy="23" r="3.5" fill="#334155"/><circle cx="32" cy="23" r="3.5" fill="#334155"/><circle cx="44" cy="23" r="3.5" fill="#334155"/></svg>"##,
    }
}

fn position_svg(pos: DockPosition) -> &'static str {
    match pos {
        DockPosition::Bottom => r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 36 26" fill="none" stroke="currentColor" stroke-width="1.6"><rect x="2" y="2" width="32" height="22" rx="4"/><rect x="9" y="18" width="18" height="3" rx="1.5" fill="currentColor" stroke="none"/></svg>"##,
        DockPosition::Top => r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 36 26" fill="none" stroke="currentColor" stroke-width="1.6"><rect x="2" y="2" width="32" height="22" rx="4"/><rect x="9" y="5" width="18" height="3" rx="1.5" fill="currentColor" stroke="none"/></svg>"##,
        DockPosition::Left => r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 36 26" fill="none" stroke="currentColor" stroke-width="1.6"><rect x="2" y="2" width="32" height="22" rx="4"/><rect x="5" y="6" width="3" height="14" rx="1.5" fill="currentColor" stroke="none"/></svg>"##,
        DockPosition::Right => r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 36 26" fill="none" stroke="currentColor" stroke-width="1.6"><rect x="2" y="2" width="32" height="22" rx="4"/><rect x="28" y="6" width="3" height="14" rx="1.5" fill="currentColor" stroke="none"/></svg>"##,
    }
}

fn svg_to_paintable(
    svg_str: &str,
    width: u32,
    height: u32,
    tint_rgba: Option<[u8; 4]>,
) -> gdk::MemoryTexture {
    let mut svg = svg_str.to_string();
    if let Some([r, g, b, _]) = tint_rgba {
        let hex = format!("#{r:02x}{g:02x}{b:02x}");
        svg = svg.replace("currentColor", &hex);
    } else {
        svg = svg.replace("currentColor", "#808694");
    }

    let opt = resvg::usvg::Options::default();
    let mut pixmap = Pixmap::new(width * 2, height * 2).unwrap();
    if let Ok(tree) = resvg::usvg::Tree::from_data(svg.as_bytes(), &opt) {
        let sz = tree.size();
        let sx = (width * 2) as f32 / sz.width().max(1.0);
        let sy = (height * 2) as f32 / sz.height().max(1.0);
        let scale = sx.min(sy);
        let tx = ((width * 2) as f32 - sz.width() * scale) * 0.5;
        let ty = ((height * 2) as f32 - sz.height() * scale) * 0.5;
        resvg::render(
            &tree,
            Transform::from_scale(scale, scale).post_translate(tx, ty),
            &mut pixmap.as_mut(),
        );
    }

    let bytes = glib::Bytes::from(pixmap.data());
    gdk::MemoryTexture::new(
        (width * 2) as i32,
        (height * 2) as i32,
        gdk::MemoryFormat::R8g8b8a8Premultiplied,
        &bytes,
        (width * 2 * 4) as usize,
    )
}

fn svg_image(svg: &str, width: u32, height: u32, tint: Option<[u8; 4]>) -> gtk4::Image {
    let tex = svg_to_paintable(svg, width, height, tint);
    let img = gtk4::Image::from_paintable(Some(&tex));
    img.set_pixel_size(width.max(height) as i32);
    img
}

fn adaptive_tint() -> [u8; 4] {
    if adw::StyleManager::default().is_dark() {
        [235, 238, 245, 255]
    } else {
        [38, 42, 52, 255]
    }
}

fn register_custom_icons() {
    let base = dirs::data_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("/tmp"))
        .join("drizzle/icons");
    let actions = base.join("hicolor/scalable/actions");
    let apps = base.join("hicolor/scalable/apps");
    let _ = std::fs::create_dir_all(&actions);
    let _ = std::fs::create_dir_all(&apps);

    let _ = std::fs::write(actions.join("drizzle-appearance-symbolic.svg"), SVG_APPEARANCE);
    let _ = std::fs::write(actions.join("drizzle-layout-symbolic.svg"), SVG_LAYOUT);
    let _ = std::fs::write(actions.join("drizzle-motion-symbolic.svg"), SVG_MOTION);
    let _ = std::fs::write(actions.join("drizzle-system-symbolic.svg"), SVG_SYSTEM);
    let _ = std::fs::write(actions.join("drizzle-applets-symbolic.svg"), SVG_APPLETS);
    let _ = std::fs::write(apps.join("drizzle.svg"), drizzle::icons::DRIZZLE_APP_ICON_SVG);

    // Also update standard XDG hicolor icon so the dock & launcher immediately pick up the logo
    if let Some(data_home) = dirs::data_dir() {
        let user_apps = data_home.join("icons/hicolor/scalable/apps");
        if std::fs::create_dir_all(&user_apps).is_ok() {
            let _ = std::fs::write(
                user_apps.join("drizzle.svg"),
                drizzle::icons::DRIZZLE_APP_ICON_SVG,
            );
        }
    }

    if let Some(display) = gdk::Display::default() {
        let theme = gtk4::IconTheme::for_display(&display);
        theme.add_search_path(&base);
    }
}

fn install_ui_css() {
    let css = r#"
        .drizzle-sidebar {
            background-color: alpha(@window_fg_color, 0.025);
        }
        .drizzle-brand {
            padding: 12px 14px 10px 14px;
            margin: 6px 8px 4px 8px;
            border-radius: 12px;
            background-color: alpha(@window_fg_color, 0.04);
        }
        .drizzle-sidebar list.navigation-sidebar row {
            border-radius: 10px;
            margin: 2px 8px;
            padding: 2px 4px;
        }
        .drizzle-preview {
            border-radius: 8px;
            border: 1px solid alpha(@window_fg_color, 0.14);
        }
        .drizzle-status-pill {
            padding: 6px 10px;
            margin: 8px 10px 10px 10px;
            border-radius: 999px;
            background-color: alpha(@window_fg_color, 0.05);
            font-size: 12px;
        }
    "#;
    let provider = gtk4::CssProvider::new();
    provider.load_from_data(css);
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

pub fn run_gui() -> Result<(), String> {
    let app = adw::Application::builder().application_id(APP_ID).build();

    app.connect_activate(|app| {
        adw::StyleManager::default().set_color_scheme(adw::ColorScheme::Default);
        install_ui_css();
        register_custom_icons();
        build_ui(app);
    });

    app.run_with_args::<&str>(&[]);
    Ok(())
}

fn ensure_bars_populated(cfg: &mut Config) {
    if cfg.bars.is_empty() {
        cfg.bars.push(cfg.primary_as_bar());
    }
}

fn sync_primary_from_bar0(cfg: &mut Config) {
    if let Some(b0) = cfg.bars.first() {
        cfg.theme = b0.theme;
        cfg.position = b0.position;
        cfg.alignment = b0.alignment;
        cfg.visibility = b0.visibility;
        cfg.window_grouping = b0.window_grouping;
        cfg.badge_color = b0.badge_color.clone();
        cfg.custom_bg_enabled = b0.custom_bg_enabled;
        cfg.custom_bg_color = b0.custom_bg_color.clone();
        cfg.custom_bg_semi_transparent = b0.custom_bg_semi_transparent;
        cfg.custom_bg_opacity = b0.custom_bg_opacity;
        cfg.transparent_border = b0.transparent_border;
        cfg.bar_filter = b0.filter;
        cfg.icon_size = b0.icon_size;
        cfg.magnification_enabled = b0.magnification_enabled;
        cfg.magnification_scale = b0.magnification_scale;
        cfg.magnification_radius = b0.magnification_radius;
        cfg.bounce_enabled = b0.bounce_enabled;
        cfg.drag_reorder_enabled = b0.drag_reorder_enabled;
        cfg.animation_speed = b0.animation_speed;
        cfg.bottom_margin = b0.bottom_margin;
        cfg.icon_spacing = b0.icon_spacing;
        cfg.liquid_glass = b0.liquid_glass;
        cfg.glass_icon_mode = b0.glass_icon_mode;
        cfg.applets = b0.applets.clone();
        cfg.pinned_apps = b0.pinned_apps.clone();
    }
}

fn send_reload_or_toast(toast_overlay: &adw::ToastOverlay, fallback: &str) {
    match ipc::send_command(&IpcCommand::Reload) {
        Ok(resp) => {
            if !resp.ok {
                toast_overlay.add_toast(adw::Toast::new(&resp.message));
            }
        }
        Err(_) => {
            toast_overlay.add_toast(adw::Toast::new(fallback));
        }
    }
}

fn mutate_selected_bar<F>(
    cfg: &Rc<RefCell<Config>>,
    selected_idx: &Rc<Cell<usize>>,
    toast_overlay: &adw::ToastOverlay,
    fallback: &str,
    f: F,
) where
    F: FnOnce(&mut BarConfig),
{
    let mut c = cfg.borrow_mut();
    ensure_bars_populated(&mut c);
    let idx = selected_idx.get().min(c.bars.len().saturating_sub(1));
    if let Some(bar) = c.bars.get_mut(idx) {
        f(bar);
    }
    sync_primary_from_bar0(&mut c);
    let _ = c.save();
    drop(c);
    send_reload_or_toast(toast_overlay, fallback);
}

fn build_ui(app: &adw::Application) {
    let mut initial_cfg = Config::load();
    ensure_bars_populated(&mut initial_cfg);
    let cfg = Rc::new(RefCell::new(initial_cfg));
    let selected_bar = Rc::new(Cell::new(0usize));
    let updating = Rc::new(Cell::new(false));
    let toast_overlay = adw::ToastOverlay::new();

    let stack = gtk4::Stack::new();
    stack.set_transition_type(gtk4::StackTransitionType::Crossfade);
    stack.set_vexpand(true);
    stack.set_hexpand(true);

    // ------------------------------------------------------------------
    // Pane 1: Appearance (scoped to selected bar)
    // ------------------------------------------------------------------
    let appearance_page = adw::PreferencesPage::new();
    let theme_group = adw::PreferencesGroup::builder()
        .title("Theme & Material")
        .description("Applies to the selected bar.")
        .build();

    let themes = [
        (ThemePreset::Liquid, "Liquid (Compositor)", "Pure transparent capsule for Lniri liquid-glass shaders"),
        (ThemePreset::LiquidGlass, "Liquid Glass", "Adaptive refractive glass with specular meniscus & lens dispersion"),
        (ThemePreset::Blur, "Blur", "Smooth blurred backdrop with no edge lights"),
        (ThemePreset::Transparent, "Transparent", "Clear background with optional 1px glass border"),
    ];

    let liquid_glass_group = adw::PreferencesGroup::builder()
        .title("Liquid Glass Tuning")
        .description("Customize refraction, roundness, and sheen for Liquid Glass (0 extra RAM — runs on GPU).")
        .build();

    let lg_save_gen = Rc::new(Cell::new(0u64));

    let make_lg_slider = |title: &str,
                          subtitle: &str,
                          setter: fn(&mut LiquidGlassParams, f32)|
     -> gtk4::Scale {
        let row = adw::ActionRow::builder()
            .title(title)
            .subtitle(subtitle)
            .build();
        let scale = gtk4::Scale::with_range(Orientation::Horizontal, 0.0, 1.0, 0.05);
        scale.set_size_request(180, -1);
        scale.set_draw_value(true);
        scale.set_value_pos(gtk4::PositionType::Left);
        scale.set_valign(gtk4::Align::Center);
        row.add_suffix(&scale);

        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let upd_c = updating.clone();
        let save_gen_c = lg_save_gen.clone();
        scale.connect_value_changed(move |s| {
            if upd_c.get() {
                return;
            }
            let val = s.value() as f32;
            let bar_index = {
                let mut c = cfg_c.borrow_mut();
                ensure_bars_populated(&mut c);
                let idx = sel_c.get().min(c.bars.len().saturating_sub(1));
                if let Some(b) = c.bars.get_mut(idx) {
                    setter(&mut b.liquid_glass, val);
                }
                sync_primary_from_bar0(&mut c);
                idx
            };
            let params = cfg_c
                .borrow()
                .bars
                .get(bar_index)
                .map(|b| b.liquid_glass)
                .unwrap_or_default();
            let _ = ipc::send_command(&IpcCommand::SetLiquidGlass { bar_index, params });

            // Debounce disk save to avoid writing config.toml on every drag tick
            let gen = save_gen_c.get().wrapping_add(1);
            save_gen_c.set(gen);
            let cfg_save = cfg_c.clone();
            let save_gen_check = save_gen_c.clone();
            glib::timeout_add_local_once(std::time::Duration::from_millis(250), move || {
                if save_gen_check.get() == gen {
                    let _ = cfg_save.borrow().save();
                }
            });
        });

        liquid_glass_group.add(&row);
        scale
    };

    let lg_refraction_scale = make_lg_slider(
        "Lens Refraction",
        "Curved edge warp & optical magnification",
        |g, v| g.refraction = v,
    );
    let lg_dispersion_scale = make_lg_slider(
        "Chromatic Dispersion",
        "Subtle RGB prism split along the meniscus edge",
        |g, v| g.dispersion = v,
    );
    let lg_frost_scale = make_lg_slider(
        "Frost Diffusion",
        "Center optical softness (0 = crystal clear)",
        |g, v| g.frost = v,
    );
    let lg_tint_scale = make_lg_slider(
        "Glass Tint",
        "Neutral translucent glass fill opacity",
        |g, v| g.tint = v,
    );
    let lg_rim_scale = make_lg_slider(
        "Specular Rim & Bevel",
        "Bright edge highlight, cursor glint & 3D meniscus",
        |g, v| g.rim = v,
    );
    let lg_roundness_scale = make_lg_slider(
        "Corner Roundness",
        "From rounded rectangle to full capsule pill",
        |g, v| g.roundness = v,
    );

    let lg_reset_row = adw::ActionRow::builder()
        .title("Reset Liquid Glass")
        .subtitle("Restore balanced macOS-style defaults")
        .build();
    let lg_reset_btn = gtk4::Button::with_label("Reset Defaults");
    lg_reset_btn.set_valign(gtk4::Align::Center);
    lg_reset_row.add_suffix(&lg_reset_btn);
    {
        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let upd_c = updating.clone();
        let toast_c = toast_overlay.clone();
        let r_ref = lg_refraction_scale.clone();
        let r_disp = lg_dispersion_scale.clone();
        let r_frost = lg_frost_scale.clone();
        let r_tint = lg_tint_scale.clone();
        let r_rim = lg_rim_scale.clone();
        let r_round = lg_roundness_scale.clone();
        lg_reset_btn.connect_clicked(move |_| {
            let def = LiquidGlassParams::default();
            upd_c.set(true);
            r_ref.set_value(def.refraction as f64);
            r_disp.set_value(def.dispersion as f64);
            r_frost.set_value(def.frost as f64);
            r_tint.set_value(def.tint as f64);
            r_rim.set_value(def.rim as f64);
            r_round.set_value(def.roundness as f64);
            upd_c.set(false);
            mutate_selected_bar(&cfg_c, &sel_c, &toast_c, "Reset Liquid Glass", |b| {
                b.liquid_glass = def;
            });
        });
    }
    liquid_glass_group.add(&lg_reset_row);

    let glass_icons_group = adw::PreferencesGroup::builder()
        .title("Glass Icons")
        .description("Works across all themes (Liquid, Liquid Glass, Blur, Transparent & Custom).")
        .build();
    let glass_icon_row = adw::ActionRow::builder()
        .title("Monochrome Glass Icons")
        .subtitle("Normal: bright parts silver • Inverse: colored/dark parts silver (0 new PNGs)")
        .build();
    let glass_icon_dd = gtk4::DropDown::from_strings(&["Off", "Normal", "Inverse"]);
    glass_icon_dd.set_valign(gtk4::Align::Center);
    glass_icon_row.add_suffix(&glass_icon_dd);
    {
        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let upd_c = updating.clone();
        let toast_c = toast_overlay.clone();
        glass_icon_dd.connect_selected_notify(move |dd| {
            if upd_c.get() {
                return;
            }
            let mode = match dd.selected() {
                1 => GlassIconMode::Normal,
                2 => GlassIconMode::Inverse,
                _ => GlassIconMode::Off,
            };
            mutate_selected_bar(&cfg_c, &sel_c, &toast_c, "Saved Glass Icons mode", |b| {
                b.glass_icon_mode = mode;
            });
        });
    }
    glass_icons_group.add(&glass_icon_row);

    let mut theme_radios: Vec<(ThemePreset, gtk4::CheckButton)> = Vec::new();
    let mut first_theme_radio: Option<gtk4::CheckButton> = None;
    for (preset, title, subtitle) in themes {
        let row = adw::ActionRow::builder()
            .title(title)
            .subtitle(subtitle)
            .activatable(true)
            .build();
        let preview = svg_image(theme_preview_svg(preset), 52, 32, None);
        preview.set_pixel_size(48);
        preview.add_css_class("drizzle-preview");
        row.add_prefix(&preview);

        let radio = gtk4::CheckButton::new();
        if let Some(ref head) = first_theme_radio {
            radio.set_group(Some(head));
        } else {
            first_theme_radio = Some(radio.clone());
        }
        radio.set_valign(gtk4::Align::Center);
        row.add_suffix(&radio);
        row.set_activatable_widget(Some(&radio));

        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let upd_c = updating.clone();
        let toast_c = toast_overlay.clone();
        let lg_group_c = liquid_glass_group.clone();
        radio.connect_toggled(move |btn| {
            if !btn.is_active() {
                return;
            }
            lg_group_c.set_visible(preset == ThemePreset::LiquidGlass);
            if upd_c.get() {
                return;
            }
            mutate_selected_bar(&cfg_c, &sel_c, &toast_c, "Saved theme", |b| {
                b.theme = preset;
            });
        });

        theme_radios.push((preset, radio));
        theme_group.add(&row);
    }

    let solid_bg_group = adw::PreferencesGroup::builder()
        .title("Custom Background")
        .description("Choose a custom solid or semi-transparent colored layer for the selected dock bar.")
        .build();
    let custom_bg_switch = adw::SwitchRow::builder()
        .title("Custom Background Color")
        .subtitle("Apply your chosen color to the dock background")
        .build();
    {
        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let upd_c = updating.clone();
        let toast_c = toast_overlay.clone();
        custom_bg_switch.connect_active_notify(move |sw| {
            if upd_c.get() {
                return;
            }
            let enabled = sw.is_active();
            mutate_selected_bar(&cfg_c, &sel_c, &toast_c, "Saved background mode", |b| {
                b.custom_bg_enabled = enabled;
            });
        });
    }
    let bg_color_row = adw::ActionRow::builder()
        .title("Background Color")
        .subtitle("Dock background color when enabled")
        .build();
    #[allow(deprecated)]
    let bg_color_btn = gtk4::ColorButton::new();
    bg_color_btn.set_title("Select Dock Background Color");
    bg_color_btn.set_use_alpha(false);
    bg_color_btn.set_valign(gtk4::Align::Center);
    bg_color_row.add_suffix(&bg_color_btn);
    {
        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let upd_c = updating.clone();
        let toast_c = toast_overlay.clone();
        #[allow(deprecated)]
        bg_color_btn.connect_rgba_notify(move |btn| {
            if upd_c.get() {
                return;
            }
            let rgba = btn.rgba();
            let hex = format!(
                "#{:02x}{:02x}{:02x}",
                (rgba.red().clamp(0.0, 1.0) * 255.0).round() as u8,
                (rgba.green().clamp(0.0, 1.0) * 255.0).round() as u8,
                (rgba.blue().clamp(0.0, 1.0) * 255.0).round() as u8
            );
            mutate_selected_bar(&cfg_c, &sel_c, &toast_c, "Saved background color", |b| {
                b.custom_bg_color = hex;
                b.custom_bg_enabled = true;
            });
        });
    }

    let bg_opacity_row = adw::ActionRow::builder()
        .title("Color Thickness")
        .subtitle("Adjust opacity / thickness of the semi-transparent color layer")
        .build();
    let bg_opacity_scale = gtk4::Scale::with_range(Orientation::Horizontal, 0.05, 0.95, 0.05);
    bg_opacity_scale.set_size_request(180, -1);
    bg_opacity_scale.set_draw_value(true);
    bg_opacity_scale.set_value_pos(gtk4::PositionType::Left);
    bg_opacity_scale.set_valign(gtk4::Align::Center);
    bg_opacity_row.add_suffix(&bg_opacity_scale);
    {
        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let upd_c = updating.clone();
        let toast_c = toast_overlay.clone();
        bg_opacity_scale.connect_value_changed(move |s| {
            if upd_c.get() {
                return;
            }
            let val = s.value() as f32;
            mutate_selected_bar(&cfg_c, &sel_c, &toast_c, "Saved color thickness", |b| {
                b.custom_bg_opacity = val;
            });
        });
    }

    let semi_transparent_switch = adw::SwitchRow::builder()
        .title("Semi-Transparent Layer")
        .subtitle("Blend selected color transparently so the dock background shows through")
        .build();
    {
        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let upd_c = updating.clone();
        let toast_c = toast_overlay.clone();
        let opacity_row_c = bg_opacity_row.clone();
        semi_transparent_switch.connect_active_notify(move |sw| {
            let enabled = sw.is_active();
            opacity_row_c.set_visible(enabled);
            if upd_c.get() {
                return;
            }
            mutate_selected_bar(&cfg_c, &sel_c, &toast_c, "Saved semi-transparent layer", |b| {
                b.custom_bg_semi_transparent = enabled;
                if enabled {
                    b.custom_bg_enabled = true;
                }
            });
        });
    }

    solid_bg_group.add(&custom_bg_switch);
    solid_bg_group.add(&bg_color_row);
    solid_bg_group.add(&semi_transparent_switch);
    solid_bg_group.add(&bg_opacity_row);

    let border_group = adw::PreferencesGroup::builder()
        .title("Transparent Options")
        .build();
    let border_row = adw::SwitchRow::builder()
        .title("Show 1px Glass Border")
        .subtitle("Applies when the selected bar uses the Transparent theme")
        .build();
    {
        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let upd_c = updating.clone();
        let toast_c = toast_overlay.clone();
        border_row.connect_active_notify(move |sw| {
            if upd_c.get() {
                return;
            }
            let border = sw.is_active();
            mutate_selected_bar(&cfg_c, &sel_c, &toast_c, "Saved border option", |b| {
                b.transparent_border = border;
            });
        });
    }
    border_group.add(&border_row);

    appearance_page.add(&theme_group);
    appearance_page.add(&liquid_glass_group);
    appearance_page.add(&glass_icons_group);
    appearance_page.add(&solid_bg_group);
    appearance_page.add(&border_group);

    // ------------------------------------------------------------------
    // Pane 2: Layout (Filter, Position, Visibility, Multi-Window)
    // ------------------------------------------------------------------
    let layout_page = adw::PreferencesPage::new();

    let filter_group = adw::PreferencesGroup::builder()
        .title("Bar Content Filter")
        .description("Choose which applications appear on the selected bar.")
        .build();
    let filters = [
        (BarFilter::All, "All Apps", "Show both open and pinned apps"),
        (BarFilter::PinnedOnly, "Pinned Only", "Show only apps pinned to this bar"),
        (BarFilter::OpenOnly, "Open Apps Only", "Show only currently running temporary apps"),
        (BarFilter::WorkspaceFocused, "Active Workspace Only", "Show only apps open on the focused workspace"),
    ];
    let mut filter_radios: Vec<(BarFilter, gtk4::CheckButton)> = Vec::new();
    let mut first_filter_radio: Option<gtk4::CheckButton> = None;
    for (fmode, title, subtitle) in filters {
        let row = adw::ActionRow::builder()
            .title(title)
            .subtitle(subtitle)
            .activatable(true)
            .build();
        let radio = gtk4::CheckButton::new();
        if let Some(ref head) = first_filter_radio {
            radio.set_group(Some(head));
        } else {
            first_filter_radio = Some(radio.clone());
        }
        radio.set_valign(gtk4::Align::Center);
        row.add_suffix(&radio);
        row.set_activatable_widget(Some(&radio));

        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let upd_c = updating.clone();
        let toast_c = toast_overlay.clone();
        radio.connect_toggled(move |btn| {
            if upd_c.get() || !btn.is_active() {
                return;
            }
            mutate_selected_bar(&cfg_c, &sel_c, &toast_c, "Saved content filter", |b| {
                b.filter = fmode;
            });
        });

        filter_radios.push((fmode, radio));
        filter_group.add(&row);
    }

    let pos_group = adw::PreferencesGroup::builder()
        .title("Screen Position")
        .build();
    let align_row = adw::ActionRow::builder()
        .title("Bar Alignment")
        .subtitle("Anchor position along the selected screen edge")
        .build();
    let align_dropdown = gtk4::DropDown::from_strings(&["Center", "Left", "Right"]);
    align_dropdown.set_valign(gtk4::Align::Center);
    align_row.add_suffix(&align_dropdown);

    let set_align_labels = |dd: &gtk4::DropDown, pos: DockPosition, align: BarAlignment| {
        let labels = if pos.is_vertical() {
            ["Center", "Top", "Bottom"]
        } else {
            ["Center", "Left", "Right"]
        };
        let model = gtk4::StringList::new(&labels);
        dd.set_model(Some(&model));
        let idx = match align {
            BarAlignment::Center => 0,
            BarAlignment::Start => 1,
            BarAlignment::End => 2,
        };
        dd.set_selected(idx);
    };

    {
        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let upd_c = updating.clone();
        let toast_c = toast_overlay.clone();
        align_dropdown.connect_selected_notify(move |dd| {
            if upd_c.get() {
                return;
            }
            let align = match dd.selected() {
                1 => BarAlignment::Start,
                2 => BarAlignment::End,
                _ => BarAlignment::Center,
            };
            mutate_selected_bar(&cfg_c, &sel_c, &toast_c, "Saved alignment", |b| {
                b.alignment = align;
            });
        });
    }
    let positions = [
        (DockPosition::Bottom, "Bottom", "Horizontal bar centered at the bottom edge"),
        (DockPosition::Top, "Top", "Horizontal bar centered at the top edge"),
        (DockPosition::Left, "Left", "Vertical bar centered on the left edge"),
        (DockPosition::Right, "Right", "Vertical bar centered on the right edge"),
    ];
    let mut pos_radios: Vec<(DockPosition, gtk4::CheckButton)> = Vec::new();
    let mut first_pos_radio: Option<gtk4::CheckButton> = None;
    for (pos, title, subtitle) in positions {
        let row = adw::ActionRow::builder()
            .title(title)
            .subtitle(subtitle)
            .activatable(true)
            .build();
        let icon = svg_image(position_svg(pos), 32, 24, Some(adaptive_tint()));
        icon.set_pixel_size(32);
        row.add_prefix(&icon);

        let radio = gtk4::CheckButton::new();
        if let Some(ref head) = first_pos_radio {
            radio.set_group(Some(head));
        } else {
            first_pos_radio = Some(radio.clone());
        }
        radio.set_valign(gtk4::Align::Center);
        row.add_suffix(&radio);
        row.set_activatable_widget(Some(&radio));

        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let upd_c = updating.clone();
        let toast_c = toast_overlay.clone();
        let align_dd_c = align_dropdown.clone();
        radio.connect_toggled(move |btn| {
            if upd_c.get() || !btn.is_active() {
                return;
            }
            let cur_align = {
                let c = cfg_c.borrow();
                let idx = sel_c.get().min(c.bars.len().saturating_sub(1));
                c.bars.get(idx).map(|b| b.alignment).unwrap_or_default()
            };
            upd_c.set(true);
            set_align_labels(&align_dd_c, pos, cur_align);
            upd_c.set(false);
            mutate_selected_bar(&cfg_c, &sel_c, &toast_c, "Saved position", |b| {
                b.position = pos;
            });
        });

        pos_radios.push((pos, radio));
        pos_group.add(&row);
    }
    pos_group.add(&align_row);

    let vis_group = adw::PreferencesGroup::builder()
        .title("Visibility Mode")
        .build();
    let vis_modes = [
        (VisibilityMode::AlwaysShow, "Always Show", "Keep this bar visible at all times"),
        (VisibilityMode::SmartHide, "Smart Hide", "Hide automatically when a window occupies the active workspace"),
        (VisibilityMode::AutoHide, "Auto Hide", "Slide out of view and reveal on screen-edge hover"),
    ];
    let mut vis_radios: Vec<(VisibilityMode, gtk4::CheckButton)> = Vec::new();
    let mut first_vis_radio: Option<gtk4::CheckButton> = None;
    for (mode, title, subtitle) in vis_modes {
        let row = adw::ActionRow::builder()
            .title(title)
            .subtitle(subtitle)
            .activatable(true)
            .build();
        let radio = gtk4::CheckButton::new();
        if let Some(ref head) = first_vis_radio {
            radio.set_group(Some(head));
        } else {
            first_vis_radio = Some(radio.clone());
        }
        radio.set_valign(gtk4::Align::Center);
        row.add_suffix(&radio);
        row.set_activatable_widget(Some(&radio));

        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let upd_c = updating.clone();
        let toast_c = toast_overlay.clone();
        radio.connect_toggled(move |btn| {
            if upd_c.get() || !btn.is_active() {
                return;
            }
            mutate_selected_bar(&cfg_c, &sel_c, &toast_c, "Saved visibility", |b| {
                b.visibility = mode;
            });
        });

        vis_radios.push((mode, radio));
        vis_group.add(&row);
    }

    let grouping_group = adw::PreferencesGroup::builder()
        .title("Multi-Window Behavior")
        .build();
    let grouping_modes = [
        (WindowGroupingMode::Badge, "Badge Count", "Group into one icon with a top-right count badge and hover switcher"),
        (WindowGroupingMode::Separate, "Separate Icons", "Show a separate dock icon for each open window"),
    ];
    let mut grp_radios: Vec<(WindowGroupingMode, gtk4::CheckButton)> = Vec::new();
    let mut first_grp_radio: Option<gtk4::CheckButton> = None;
    for (gmode, title, subtitle) in grouping_modes {
        let row = adw::ActionRow::builder()
            .title(title)
            .subtitle(subtitle)
            .activatable(true)
            .build();
        let radio = gtk4::CheckButton::new();
        if let Some(ref head) = first_grp_radio {
            radio.set_group(Some(head));
        } else {
            first_grp_radio = Some(radio.clone());
        }
        radio.set_valign(gtk4::Align::Center);
        row.add_suffix(&radio);
        row.set_activatable_widget(Some(&radio));

        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let upd_c = updating.clone();
        let toast_c = toast_overlay.clone();
        radio.connect_toggled(move |btn| {
            if upd_c.get() || !btn.is_active() {
                return;
            }
            mutate_selected_bar(&cfg_c, &sel_c, &toast_c, "Saved grouping mode", |b| {
                b.window_grouping = gmode;
            });
        });

        grp_radios.push((gmode, radio));
        grouping_group.add(&row);
    }

    let badge_color_row = adw::ActionRow::builder()
        .title("Badge Dot Color")
        .subtitle("Color of the top-right window count badge")
        .build();
    #[allow(deprecated)]
    let color_btn = gtk4::ColorButton::new();
    color_btn.set_title("Select Badge Color");
    color_btn.set_use_alpha(false);
    color_btn.set_valign(gtk4::Align::Center);
    badge_color_row.add_suffix(&color_btn);
    {
        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let upd_c = updating.clone();
        let toast_c = toast_overlay.clone();
        #[allow(deprecated)]
        color_btn.connect_rgba_notify(move |btn| {
            if upd_c.get() {
                return;
            }
            let rgba = btn.rgba();
            let hex = format!(
                "#{:02x}{:02x}{:02x}",
                (rgba.red().clamp(0.0, 1.0) * 255.0).round() as u8,
                (rgba.green().clamp(0.0, 1.0) * 255.0).round() as u8,
                (rgba.blue().clamp(0.0, 1.0) * 255.0).round() as u8
            );
            mutate_selected_bar(&cfg_c, &sel_c, &toast_c, "Saved badge color", |b| {
                b.badge_color = hex;
            });
        });
    }
    grouping_group.add(&badge_color_row);

    layout_page.add(&filter_group);
    layout_page.add(&pos_group);
    layout_page.add(&vis_group);
    layout_page.add(&grouping_group);

    // ------------------------------------------------------------------
    // Pane 3: Motion & Icons (scoped to selected bar)
    // ------------------------------------------------------------------
    let motion_page = adw::PreferencesPage::new();
    let size_group = adw::PreferencesGroup::builder()
        .title("Icon Sizing & Magnification")
        .build();

    let size_row = adw::ActionRow::builder()
        .title("Base Icon Size")
        .subtitle("28 px to 96 px")
        .build();
    let size_scale = gtk4::Scale::with_range(Orientation::Horizontal, 28.0, 96.0, 2.0);
    size_scale.set_size_request(200, -1);
    size_scale.set_draw_value(true);
    size_scale.set_value_pos(gtk4::PositionType::Left);
    size_scale.set_valign(gtk4::Align::Center);
    size_row.add_suffix(&size_scale);
    {
        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let upd_c = updating.clone();
        let toast_c = toast_overlay.clone();
        size_scale.connect_value_changed(move |sc| {
            if upd_c.get() {
                return;
            }
            let px = sc.value() as f32;
            mutate_selected_bar(&cfg_c, &sel_c, &toast_c, "Saved icon size", |b| {
                b.icon_size = px;
            });
        });
    }
    size_group.add(&size_row);

    let mag_switch = adw::SwitchRow::builder()
        .title("Hover Magnification")
        .subtitle("Smooth Gaussian scale wave across neighboring icons")
        .build();
    let mag_scale_row = adw::ActionRow::builder()
        .title("Magnification Factor")
        .subtitle("1.0x to 2.2x")
        .build();
    let mag_scale = gtk4::Scale::with_range(Orientation::Horizontal, 1.0, 2.2, 0.05);
    mag_scale.set_size_request(200, -1);
    mag_scale.set_draw_value(true);
    mag_scale.set_value_pos(gtk4::PositionType::Left);
    mag_scale.set_valign(gtk4::Align::Center);
    mag_scale_row.add_suffix(&mag_scale);

    {
        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let upd_c = updating.clone();
        let toast_c = toast_overlay.clone();
        mag_switch.connect_active_notify(move |sw| {
            if upd_c.get() {
                return;
            }
            let enabled = sw.is_active();
            mutate_selected_bar(&cfg_c, &sel_c, &toast_c, "Saved magnification", |b| {
                b.magnification_enabled = enabled;
            });
        });
    }
    {
        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let upd_c = updating.clone();
        let toast_c = toast_overlay.clone();
        mag_scale.connect_value_changed(move |sc| {
            if upd_c.get() {
                return;
            }
            let factor = sc.value() as f32;
            mutate_selected_bar(&cfg_c, &sel_c, &toast_c, "Saved magnification scale", |b| {
                b.magnification_scale = factor;
            });
        });
    }
    size_group.add(&mag_switch);
    size_group.add(&mag_scale_row);

    let anim_group = adw::PreferencesGroup::builder()
        .title("Motion & Feedback")
        .build();
    let bounce_switch = adw::SwitchRow::builder()
        .title("Launch Bounce")
        .subtitle("Animate icons when launching an application")
        .build();
    {
        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let upd_c = updating.clone();
        let toast_c = toast_overlay.clone();
        bounce_switch.connect_active_notify(move |sw| {
            if upd_c.get() {
                return;
            }
            let enabled = sw.is_active();
            mutate_selected_bar(&cfg_c, &sel_c, &toast_c, "Saved bounce", |b| {
                b.bounce_enabled = enabled;
            });
        });
    }

    let speed_row = adw::ActionRow::builder()
        .title("Animation Speed")
        .subtitle("0.25x (slow) to 3.0x (snappy)")
        .build();
    let speed_scale = gtk4::Scale::with_range(Orientation::Horizontal, 0.25, 3.0, 0.05);
    speed_scale.set_size_request(200, -1);
    speed_scale.set_draw_value(true);
    speed_scale.set_value_pos(gtk4::PositionType::Left);
    speed_scale.set_valign(gtk4::Align::Center);
    speed_row.add_suffix(&speed_scale);
    {
        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let upd_c = updating.clone();
        let toast_c = toast_overlay.clone();
        speed_scale.connect_value_changed(move |sc| {
            if upd_c.get() {
                return;
            }
            let speed = sc.value() as f32;
            mutate_selected_bar(&cfg_c, &sel_c, &toast_c, "Saved animation speed", |b| {
                b.animation_speed = speed;
            });
        });
    }

    let drag_reorder_switch = adw::SwitchRow::builder()
        .title("Drag to Reorder Apps")
        .subtitle("Click and drag dock icons to rearrange their permanent order")
        .build();
    {
        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let upd_c = updating.clone();
        let toast_c = toast_overlay.clone();
        drag_reorder_switch.connect_active_notify(move |sw| {
            if upd_c.get() {
                return;
            }
            let enabled = sw.is_active();
            mutate_selected_bar(&cfg_c, &sel_c, &toast_c, "Saved drag reorder", |b| {
                b.drag_reorder_enabled = enabled;
            });
        });
    }

    anim_group.add(&bounce_switch);
    anim_group.add(&drag_reorder_switch);
    anim_group.add(&speed_row);
    motion_page.add(&size_group);
    motion_page.add(&anim_group);

    // ------------------------------------------------------------------
    // Pane 4: System (Service & Selected Bar Pinned Apps)
    // ------------------------------------------------------------------
    let system_page = adw::PreferencesPage::new();
    let service_group = adw::PreferencesGroup::builder()
        .title("Dock Service")
        .description("Manage the background drizzle daemon and systemd user autostart.")
        .build();

    let status_row = adw::ActionRow::builder()
        .title("Daemon Status")
        .subtitle(if ipc::send_command(&IpcCommand::Status).is_ok() {
            "Running"
        } else {
            "Stopped"
        })
        .build();

    let btn_box = gtk4::Box::new(Orientation::Horizontal, 6);
    btn_box.set_valign(gtk4::Align::Center);
    let start_btn = gtk4::Button::with_label("Start");
    start_btn.add_css_class("suggested-action");
    let restart_btn = gtk4::Button::with_label("Restart");
    let stop_btn = gtk4::Button::with_label("Stop");
    stop_btn.add_css_class("destructive-action");
    btn_box.append(&start_btn);
    btn_box.append(&restart_btn);
    btn_box.append(&stop_btn);
    status_row.add_suffix(&btn_box);

    {
        let sr = status_row.clone();
        let to = toast_overlay.clone();
        start_btn.connect_clicked(move |_| match cli::start_service_cmd(false) {
            Ok(msg) => {
                sr.set_subtitle("Running");
                to.add_toast(adw::Toast::new(&msg));
            }
            Err(e) => to.add_toast(adw::Toast::new(&e)),
        });
    }
    {
        let sr = status_row.clone();
        let to = toast_overlay.clone();
        restart_btn.connect_clicked(move |_| match cli::restart_service_cmd() {
            Ok(msg) => {
                sr.set_subtitle("Running");
                to.add_toast(adw::Toast::new(&msg));
            }
            Err(e) => to.add_toast(adw::Toast::new(&e)),
        });
    }
    {
        let sr = status_row.clone();
        let to = toast_overlay.clone();
        stop_btn.connect_clicked(move |_| {
            let _ = cli::stop_service_cmd(false);
            sr.set_subtitle("Stopped");
            to.add_toast(adw::Toast::new("Stopped drizzle"));
        });
    }

    let autostart_row = adw::SwitchRow::builder()
        .title("Start Automatically on Login")
        .subtitle("Controls systemd user autostart across reboots")
        .active(!cli::is_autostart_disabled())
        .build();
    {
        let sr = status_row.clone();
        let to = toast_overlay.clone();
        autostart_row.connect_active_notify(move |sw| {
            if sw.is_active() {
                match cli::start_service_cmd(true) {
                    Ok(msg) => {
                        sr.set_subtitle("Running");
                        to.add_toast(adw::Toast::new(&msg));
                    }
                    Err(e) => to.add_toast(adw::Toast::new(&e)),
                }
            } else {
                let _ = cli::stop_service_cmd(true);
                sr.set_subtitle("Stopped");
                to.add_toast(adw::Toast::new("Disabled autostart on reboot"));
            }
        });
    }

    service_group.add(&status_row);
    service_group.add(&autostart_row);

    let low_ram_group = adw::PreferencesGroup::builder()
        .title("Ultra-Low RAM Mode")
        .description("Uses CPU wl_shm rendering (no GPU/EGL) and minimal caches. Turning this off restores your previous configuration.")
        .build();

    let low_ram_switch = adw::SwitchRow::builder()
        .title("Low RAM Mode")
        .subtitle("Auto-configure dock for minimum memory usage")
        .active(cfg.borrow().low_ram_mode)
        .build();

    let low_ram_revealer = gtk4::Revealer::builder()
        .transition_type(gtk4::RevealerTransitionType::SlideDown)
        .reveal_child(cfg.borrow().low_ram_mode)
        .build();

    let low_ram_list = gtk4::ListBox::builder()
        .selection_mode(gtk4::SelectionMode::None)
        .margin_top(6)
        .build();
    low_ram_list.add_css_class("boxed-list");

    let make_opt_check = |title: &str,
                          subtitle: &str,
                          initial: bool,
                          setter: fn(&mut drizzle::config::LowRamOptions, bool)| {
        let row = adw::ActionRow::builder()
            .title(title)
            .subtitle(subtitle)
            .build();
        let check = gtk4::CheckButton::builder()
            .active(initial)
            .valign(gtk4::Align::Center)
            .build();
        row.add_prefix(&check);
        row.set_activatable_widget(Some(&check));
        let cfg_c = cfg.clone();
        let to = toast_overlay.clone();
        check.connect_toggled(move |cb| {
            let active = cb.is_active();
            let (enabled, options) = {
                let mut c = cfg_c.borrow_mut();
                setter(&mut c.low_ram_options, active);
                let _ = c.save();
                (c.low_ram_mode, c.low_ram_options)
            };
            if ipc::send_command(&IpcCommand::SetLowRam { enabled, options }).is_ok() {
                to.add_toast(adw::Toast::new("Updated Low RAM options"));
            }
        });
        row
    };

    let init_opts = cfg.borrow().low_ram_options;
    low_ram_list.append(&make_opt_check(
        "Hover Magnification & Bounce Animations",
        "Keep smooth icon scaling and launch bounce active",
        init_opts.animations,
        |o, v| o.animations = v,
    ));
    low_ram_list.append(&make_opt_check(
        "Hover Tooltips & Window Preview Popovers",
        "Keep floating app labels and multi-window switchers",
        init_opts.tooltips,
        |o, v| o.tooltips = v,
    ));
    low_ram_list.append(&make_opt_check(
        "Bar Applets",
        "Keep Clock, System Monitor, and Launcher widgets",
        init_opts.applets,
        |o, v| o.applets = v,
    ));
    low_ram_list.append(&make_opt_check(
        "High-Res Icons (128px)",
        "Use 128px icons instead of 64px (uses more RAM)",
        init_opts.high_res_icons,
        |o, v| o.high_res_icons = v,
    ));
    low_ram_list.append(&make_opt_check(
        "GPU / Liquid Glass & Blur",
        "Re-enable EGL/OpenGL ES shaders and backdrop capture",
        init_opts.gpu_glass,
        |o, v| o.gpu_glass = v,
    ));

    low_ram_revealer.set_child(Some(&low_ram_list));

    {
        let cfg_c = cfg.clone();
        let rev_c = low_ram_revealer.clone();
        let to = toast_overlay.clone();
        low_ram_switch.connect_active_notify(move |sw| {
            let enabled = sw.is_active();
            rev_c.set_reveal_child(enabled);
            let options = {
                let mut c = cfg_c.borrow_mut();
                c.low_ram_mode = enabled;
                let _ = c.save();
                c.low_ram_options
            };
            let _ = ipc::send_command(&IpcCommand::SetLowRam { enabled, options });
            to.add_toast(adw::Toast::new(if enabled {
                "Low RAM Mode enabled"
            } else {
                "Low RAM Mode disabled — previous config restored"
            }));
        });
    }

    low_ram_group.add(&low_ram_switch);
    low_ram_group.add(&low_ram_revealer);

    let pins_group = adw::PreferencesGroup::builder()
        .title("Pinned Applications")
        .description("Apps pinned to the selected bar.")
        .build();

    let add_pin_row = adw::EntryRow::builder()
        .title("App ID (e.g. kitty, firefox, Alacritty)")
        .build();
    let add_pin_btn = gtk4::Button::new();
    add_pin_btn.set_child(Some(&svg_image(SVG_ADD, 16, 16, Some(adaptive_tint()))));
    add_pin_btn.set_valign(gtk4::Align::Center);
    add_pin_btn.add_css_class("flat");
    add_pin_btn.set_tooltip_text(Some("Pin Application"));
    add_pin_row.add_suffix(&add_pin_btn);
    pins_group.add(&add_pin_row);

    let pin_rows: Rc<RefCell<Vec<adw::ActionRow>>> = Rc::new(RefCell::new(Vec::new()));
    let rebuild_pins_slot: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::new(RefCell::new(None));
    let rebuild_pins: Rc<dyn Fn()> = {
        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let pins_g = pins_group.clone();
        let pin_rows_c = pin_rows.clone();
        let toast_c = toast_overlay.clone();
        let slot_c = rebuild_pins_slot.clone();

        Rc::new(move || {
            for old in pin_rows_c.borrow_mut().drain(..) {
                pins_g.remove(&old);
            }
            let apps = {
                let c = cfg_c.borrow();
                let idx = sel_c.get().min(c.bars.len().saturating_sub(1));
                c.bars
                    .get(idx)
                    .map(|b| b.pinned_apps.clone())
                    .unwrap_or_default()
            };
            let total = apps.len();
            for (pos, app_id) in apps.into_iter().enumerate() {
                let row = adw::ActionRow::builder().title(&app_id).build();

                let actions_box = gtk4::Box::new(Orientation::Horizontal, 2);
                actions_box.set_valign(gtk4::Align::Center);

                let up_btn = gtk4::Button::from_icon_name("go-up-symbolic");
                up_btn.add_css_class("flat");
                up_btn.set_tooltip_text(Some("Move Up"));
                up_btn.set_sensitive(pos > 0);

                let down_btn = gtk4::Button::from_icon_name("go-down-symbolic");
                down_btn.add_css_class("flat");
                down_btn.set_tooltip_text(Some("Move Down"));
                down_btn.set_sensitive(pos + 1 < total);

                let rm_btn = gtk4::Button::new();
                rm_btn.set_child(Some(&svg_image(SVG_REMOVE, 14, 14, Some(adaptive_tint()))));
                rm_btn.add_css_class("flat");
                rm_btn.set_tooltip_text(Some("Unpin"));

                actions_box.append(&up_btn);
                actions_box.append(&down_btn);
                actions_box.append(&rm_btn);
                row.add_suffix(&actions_box);

                {
                    let cfg_cc = cfg_c.clone();
                    let sel_cc = sel_c.clone();
                    let toast_cc = toast_c.clone();
                    let slot_cc = slot_c.clone();
                    up_btn.connect_clicked(move |_| {
                        mutate_selected_bar(&cfg_cc, &sel_cc, &toast_cc, "Moved app up", |b| {
                            if pos > 0 && pos < b.pinned_apps.len() {
                                b.pinned_apps.swap(pos, pos - 1);
                            }
                        });
                        if let Some(ref f) = *slot_cc.borrow() {
                            f();
                        }
                    });
                }
                {
                    let cfg_cc = cfg_c.clone();
                    let sel_cc = sel_c.clone();
                    let toast_cc = toast_c.clone();
                    let slot_cc = slot_c.clone();
                    down_btn.connect_clicked(move |_| {
                        mutate_selected_bar(&cfg_cc, &sel_cc, &toast_cc, "Moved app down", |b| {
                            if pos + 1 < b.pinned_apps.len() {
                                b.pinned_apps.swap(pos, pos + 1);
                            }
                        });
                        if let Some(ref f) = *slot_cc.borrow() {
                            f();
                        }
                    });
                }

                let app_id_c = app_id.clone();
                let cfg_cc = cfg_c.clone();
                let sel_cc = sel_c.clone();
                let toast_cc = toast_c.clone();
                let slot_cc = slot_c.clone();
                rm_btn.connect_clicked(move |_| {
                    mutate_selected_bar(&cfg_cc, &sel_cc, &toast_cc, "Unpinned app", |b| {
                        b.pinned_apps.retain(|p| !p.eq_ignore_ascii_case(&app_id_c));
                    });
                    if let Some(ref f) = *slot_cc.borrow() {
                        f();
                    }
                });

                pins_g.add(&row);
                pin_rows_c.borrow_mut().push(row);
            }
        })
    };
    *rebuild_pins_slot.borrow_mut() = Some(rebuild_pins.clone());

    {
        let entry_c = add_pin_row.clone();
        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let toast_c = toast_overlay.clone();
        let rebuild_c = rebuild_pins.clone();
        add_pin_btn.connect_clicked(move |_| {
            let app_id = entry_c.text().trim().to_string();
            if app_id.is_empty() {
                return;
            }
            mutate_selected_bar(&cfg_c, &sel_c, &toast_c, "Pinned app", |b| {
                if !b.pinned_apps.iter().any(|p| p.eq_ignore_ascii_case(&app_id)) {
                    b.pinned_apps.push(app_id.clone());
                }
            });
            entry_c.set_text("");
            rebuild_c();
        });
    }

    system_page.add(&low_ram_group);
    system_page.add(&service_group);
    system_page.add(&pins_group);

    // ------------------------------------------------------------------
    // Pane 5: Applets (App Launcher, Clock, System Monitor)
    // ------------------------------------------------------------------
    let applets_page = adw::PreferencesPage::new();
    let applets_group = adw::PreferencesGroup::builder()
        .title("Dock Applets")
        .description("Add compact live widgets to the selected dock bar.")
        .build();

    let make_applet_switch = |title: &str, subtitle: &str, kind: AppletKind| -> adw::SwitchRow {
        let row = adw::SwitchRow::builder()
            .title(title)
            .subtitle(subtitle)
            .build();
        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let upd_c = updating.clone();
        let toast_c = toast_overlay.clone();
        row.connect_active_notify(move |sw| {
            if upd_c.get() {
                return;
            }
            let enabled = sw.is_active();
            mutate_selected_bar(&cfg_c, &sel_c, &toast_c, "Updated applets", |b| {
                if enabled {
                    if !b.applets.contains(&kind) {
                        b.applets.push(kind);
                    }
                } else {
                    b.applets.retain(|a| *a != kind);
                }
            });
        });
        applets_group.add(&row);
        row
    };

    let applet_launcher_sw = make_applet_switch(
        "App Launcher",
        "Quick-launch button that opens your Wayland app launcher",
        AppletKind::AppLauncher,
    );
    let applet_clock_sw = make_applet_switch(
        "Clock",
        "Compact live time pill in the dock (click to toggle 12h/24h)",
        AppletKind::Clock,
    );
    let applet_sysmon_sw = make_applet_switch(
        "System Monitor",
        "Live CPU & RAM usage pill (reads /proc directly, ~0 RAM overhead)",
        AppletKind::SystemMonitor,
    );

    applets_page.add(&applets_group);

    // ------------------------------------------------------------------
    // Stack + Left Sidebar Navigation (zero top-left logo)
    // ------------------------------------------------------------------
    stack.add_named(&appearance_page, Some("appearance"));
    stack.add_named(&layout_page, Some("layout"));
    stack.add_named(&motion_page, Some("motion"));
    stack.add_named(&applets_page, Some("applets"));
    stack.add_named(&system_page, Some("system"));

    let sidebar_list = gtk4::ListBox::new();
    sidebar_list.add_css_class("navigation-sidebar");
    sidebar_list.set_selection_mode(gtk4::SelectionMode::Single);
    sidebar_list.set_size_request(184, -1);

    let nav_items = [
        ("appearance", "Appearance", "drizzle-appearance-symbolic"),
        ("layout", "Layout", "drizzle-layout-symbolic"),
        ("motion", "Motion", "drizzle-motion-symbolic"),
        ("applets", "Applets", "drizzle-applets-symbolic"),
        ("system", "System", "drizzle-system-symbolic"),
    ];

    for (id, label, icon_name) in nav_items {
        let row_box = gtk4::Box::new(Orientation::Horizontal, 10);
        row_box.set_margin_top(8);
        row_box.set_margin_bottom(8);
        row_box.set_margin_start(8);
        row_box.set_margin_end(8);
        let icon = gtk4::Image::from_icon_name(icon_name);
        icon.set_pixel_size(16);
        let lbl = gtk4::Label::new(Some(label));
        lbl.set_xalign(0.0);
        row_box.append(&icon);
        row_box.append(&lbl);

        let lrow = gtk4::ListBoxRow::new();
        lrow.set_child(Some(&row_box));
        lrow.set_widget_name(id);
        sidebar_list.append(&lrow);
    }

    if let Some(first) = sidebar_list.row_at_index(0) {
        sidebar_list.select_row(Some(&first));
    }
    {
        let st = stack.clone();
        sidebar_list.connect_row_selected(move |_, row| {
            if let Some(r) = row {
                st.set_visible_child_name(&r.widget_name());
            }
        });
    }

    let sidebar_scroll = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vexpand(true)
        .child(&sidebar_list)
        .build();

    let brand_box = gtk4::Box::new(Orientation::Horizontal, 10);
    brand_box.add_css_class("drizzle-brand");
    let brand_icon = svg_image(drizzle::icons::DRIZZLE_APP_ICON_SVG, 34, 34, None);
    brand_icon.set_pixel_size(34);
    let brand_text = gtk4::Box::new(Orientation::Vertical, 1);
    brand_text.set_valign(gtk4::Align::Center);
    let brand_title = gtk4::Label::new(Some("Drizzle"));
    brand_title.set_xalign(0.0);
    brand_title.add_css_class("heading");
    let brand_sub = gtk4::Label::new(Some("Liquid Glass Dock"));
    brand_sub.set_xalign(0.0);
    brand_sub.add_css_class("dim-label");
    brand_sub.add_css_class("caption");
    brand_text.append(&brand_title);
    brand_text.append(&brand_sub);
    brand_box.append(&brand_icon);
    brand_box.append(&brand_text);

    let daemon_running = ipc::send_command(&IpcCommand::Status).is_ok();
    let status_pill = gtk4::Box::new(Orientation::Horizontal, 6);
    status_pill.add_css_class("drizzle-status-pill");
    status_pill.set_halign(gtk4::Align::Center);
    let status_dot = gtk4::Label::new(Some("●"));
    if daemon_running {
        status_dot.add_css_class("success");
    } else {
        status_dot.add_css_class("dim-label");
    }
    let status_lbl = gtk4::Label::new(Some(if daemon_running {
        "Daemon Running"
    } else {
        "Daemon Stopped"
    }));
    status_lbl.add_css_class("dim-label");
    status_pill.append(&status_dot);
    status_pill.append(&status_lbl);

    let sidebar_pane = gtk4::Box::new(Orientation::Vertical, 4);
    sidebar_pane.add_css_class("drizzle-sidebar");
    sidebar_pane.set_size_request(204, -1);
    sidebar_pane.append(&brand_box);
    sidebar_pane.append(&sidebar_scroll);
    sidebar_pane.append(&status_pill);

    // ------------------------------------------------------------------
    // Top HeaderBar: Bar Selector DropDown (+ Add New Bar) + Rename Pencil + Delete
    // ------------------------------------------------------------------
    let bar_dropdown = gtk4::DropDown::from_strings(&["Bar 1"]);
    bar_dropdown.set_valign(gtk4::Align::Center);

    let rename_btn = gtk4::Button::new();
    rename_btn.set_child(Some(&svg_image(SVG_PENCIL, 15, 15, Some(adaptive_tint()))));
    rename_btn.add_css_class("flat");
    rename_btn.set_valign(gtk4::Align::Center);
    rename_btn.set_tooltip_text(Some("Rename Bar"));

    let delete_btn = gtk4::Button::new();
    delete_btn.set_child(Some(&svg_image(SVG_TRASH, 15, 15, Some(adaptive_tint()))));
    delete_btn.add_css_class("flat");
    delete_btn.set_valign(gtk4::Align::Center);
    delete_btn.set_tooltip_text(Some("Delete Bar"));

    let bar_controls = gtk4::Box::new(Orientation::Horizontal, 4);
    bar_controls.set_valign(gtk4::Align::Center);
    bar_controls.append(&bar_dropdown);
    bar_controls.append(&rename_btn);
    bar_controls.append(&delete_btn);

    let refresh_dropdown: Rc<dyn Fn()> = {
        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let upd_c = updating.clone();
        let dd_c = bar_dropdown.clone();
        let del_c = delete_btn.clone();

        Rc::new(move || {
            upd_c.set(true);
            let c = cfg_c.borrow();
            let mut names: Vec<String> = c.bars.iter().map(|b| b.name.clone()).collect();
            let bar_count = names.len();
            names.push("+ Add New Bar".to_string());
            let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
            let model = gtk4::StringList::new(&refs);
            dd_c.set_model(Some(&model));
            let idx = sel_c.get().min(bar_count.saturating_sub(1));
            sel_c.set(idx);
            dd_c.set_selected(idx as u32);
            del_c.set_sensitive(bar_count > 1);
            upd_c.set(false);
        })
    };

    let load_bar_into_ui: Rc<dyn Fn()> = {
        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let upd_c = updating.clone();
        let theme_radios_c = theme_radios.clone();
        let align_dd_c = align_dropdown.clone();
        let lg_group_c = liquid_glass_group.clone();
        let lg_ref_c = lg_refraction_scale.clone();
        let lg_disp_c = lg_dispersion_scale.clone();
        let lg_frost_c = lg_frost_scale.clone();
        let lg_tint_c = lg_tint_scale.clone();
        let lg_rim_c = lg_rim_scale.clone();
        let lg_round_c = lg_roundness_scale.clone();
        let glass_icon_dd_c = glass_icon_dd.clone();
        let custom_bg_switch_c = custom_bg_switch.clone();
        let bg_color_btn_c = bg_color_btn.clone();
        let semi_transparent_switch_c = semi_transparent_switch.clone();
        let bg_opacity_row_c = bg_opacity_row.clone();
        let bg_opacity_scale_c = bg_opacity_scale.clone();
        let border_row_c = border_row.clone();
        let filter_radios_c = filter_radios.clone();
        let pos_radios_c = pos_radios.clone();
        let vis_radios_c = vis_radios.clone();
        let grp_radios_c = grp_radios.clone();
        let color_btn_c = color_btn.clone();
        let size_scale_c = size_scale.clone();
        let mag_switch_c = mag_switch.clone();
        let mag_scale_c = mag_scale.clone();
        let bounce_switch_c = bounce_switch.clone();
        let drag_reorder_switch_c = drag_reorder_switch.clone();
        let speed_scale_c = speed_scale.clone();
        let applet_launcher_c = applet_launcher_sw.clone();
        let applet_clock_c = applet_clock_sw.clone();
        let applet_sysmon_c = applet_sysmon_sw.clone();
        let rebuild_pins_c = rebuild_pins.clone();

        Rc::new(move || {
            upd_c.set(true);
            let bar = {
                let c = cfg_c.borrow();
                let idx = sel_c.get().min(c.bars.len().saturating_sub(1));
                c.bars.get(idx).cloned().unwrap_or_default()
            };

            for (preset, r) in &theme_radios_c {
                if *preset == bar.theme {
                    r.set_active(true);
                }
            }
            set_align_labels(&align_dd_c, bar.position, bar.alignment);
            lg_group_c.set_visible(bar.theme == ThemePreset::LiquidGlass);
            lg_ref_c.set_value(bar.liquid_glass.refraction as f64);
            lg_disp_c.set_value(bar.liquid_glass.dispersion as f64);
            lg_frost_c.set_value(bar.liquid_glass.frost as f64);
            lg_tint_c.set_value(bar.liquid_glass.tint as f64);
            lg_rim_c.set_value(bar.liquid_glass.rim as f64);
            lg_round_c.set_value(bar.liquid_glass.roundness as f64);
            glass_icon_dd_c.set_selected(match bar.glass_icon_mode {
                GlassIconMode::Off => 0,
                GlassIconMode::Normal => 1,
                GlassIconMode::Inverse => 2,
            });
            border_row_c.set_active(bar.transparent_border);
            custom_bg_switch_c.set_active(bar.custom_bg_enabled);
            semi_transparent_switch_c.set_active(bar.custom_bg_semi_transparent);
            bg_opacity_row_c.set_visible(bar.custom_bg_semi_transparent);
            bg_opacity_scale_c.set_value(bar.custom_bg_opacity as f64);
            let bg_rgba = parse_hex_color(&bar.custom_bg_color).unwrap_or([0.09, 0.09, 0.11, 1.0]);
            #[allow(deprecated)]
            bg_color_btn_c.set_rgba(&gdk::RGBA::new(bg_rgba[0], bg_rgba[1], bg_rgba[2], 1.0));

            for (fmode, r) in &filter_radios_c {
                if *fmode == bar.filter {
                    r.set_active(true);
                }
            }
            for (pos, r) in &pos_radios_c {
                if *pos == bar.position {
                    r.set_active(true);
                }
            }
            for (vmode, r) in &vis_radios_c {
                if *vmode == bar.visibility {
                    r.set_active(true);
                }
            }
            for (gmode, r) in &grp_radios_c {
                if *gmode == bar.window_grouping {
                    r.set_active(true);
                }
            }

            let rgba = parse_hex_color(&bar.badge_color).unwrap_or([0.94, 0.27, 0.27, 1.0]);
            #[allow(deprecated)]
            color_btn_c.set_rgba(&gdk::RGBA::new(rgba[0], rgba[1], rgba[2], 1.0));

            size_scale_c.set_value(bar.icon_size as f64);
            mag_switch_c.set_active(bar.magnification_enabled);
            mag_scale_c.set_value(bar.magnification_scale as f64);
            bounce_switch_c.set_active(bar.bounce_enabled);
            drag_reorder_switch_c.set_active(bar.drag_reorder_enabled);
            speed_scale_c.set_value(bar.animation_speed as f64);
            applet_launcher_c.set_active(bar.applets.contains(&AppletKind::AppLauncher));
            applet_clock_c.set_active(bar.applets.contains(&AppletKind::Clock));
            applet_sysmon_c.set_active(bar.applets.contains(&AppletKind::SystemMonitor));

            upd_c.set(false);
            rebuild_pins_c();
        })
    };

    refresh_dropdown();
    load_bar_into_ui();

    // Handle bar dropdown selection (+ Add New Bar at the end)
    {
        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let upd_c = updating.clone();
        let toast_c = toast_overlay.clone();
        let refresh_dd = refresh_dropdown.clone();
        let load_ui = load_bar_into_ui.clone();

        bar_dropdown.connect_selected_notify(move |dd| {
            if upd_c.get() {
                return;
            }
            let pos = dd.selected() as usize;
            let bar_count = cfg_c.borrow().bars.len();
            if pos >= bar_count {
                let mut c = cfg_c.borrow_mut();
                ensure_bars_populated(&mut c);
                let next_num = c.bars.len() + 1;
                let next_pos = match next_num % 4 {
                    2 => DockPosition::Left,
                    3 => DockPosition::Top,
                    0 => DockPosition::Right,
                    _ => DockPosition::Bottom,
                };
                let mut new_bar = BarConfig::default();
                new_bar.id = format!("bar-{next_num}");
                new_bar.name = format!("Bar {next_num}");
                new_bar.filter = BarFilter::OpenOnly;
                new_bar.position = next_pos;
                new_bar.theme = ThemePreset::LiquidGlass;
                c.bars.push(new_bar);
                let new_idx = c.bars.len() - 1;
                sync_primary_from_bar0(&mut c);
                let _ = c.save();
                drop(c);

                sel_c.set(new_idx);
                refresh_dd();
                load_ui();
                send_reload_or_toast(&toast_c, "Added new bar");
            } else {
                sel_c.set(pos);
                load_ui();
            }
        });
    }

    // Rename popover on pencil button
    let rename_popover = gtk4::Popover::new();
    rename_popover.set_parent(&rename_btn);
    let rename_box = gtk4::Box::new(Orientation::Horizontal, 6);
    rename_box.set_margin_top(6);
    rename_box.set_margin_bottom(6);
    rename_box.set_margin_start(6);
    rename_box.set_margin_end(6);
    let rename_entry = gtk4::Entry::new();
    rename_entry.set_placeholder_text(Some("Bar name"));
    let rename_save = gtk4::Button::with_label("Save");
    rename_save.add_css_class("suggested-action");
    rename_box.append(&rename_entry);
    rename_box.append(&rename_save);
    rename_popover.set_child(Some(&rename_box));

    {
        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let pop_c = rename_popover.clone();
        let ent_c = rename_entry.clone();
        rename_btn.connect_clicked(move |_| {
            let cur_name = {
                let c = cfg_c.borrow();
                let idx = sel_c.get().min(c.bars.len().saturating_sub(1));
                c.bars.get(idx).map(|b| b.name.clone()).unwrap_or_default()
            };
            ent_c.set_text(&cur_name);
            pop_c.popup();
        });
    }
    {
        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let pop_c = rename_popover.clone();
        let ent_c = rename_entry.clone();
        let refresh_dd = refresh_dropdown.clone();
        let toast_c = toast_overlay.clone();
        rename_save.connect_clicked(move |_| {
            let new_name = ent_c.text().trim().to_string();
            if !new_name.is_empty() {
                mutate_selected_bar(&cfg_c, &sel_c, &toast_c, "Renamed bar", |b| {
                    b.name = new_name;
                });
                refresh_dd();
            }
            pop_c.popdown();
        });
    }

    // Delete selected bar button
    {
        let cfg_c = cfg.clone();
        let sel_c = selected_bar.clone();
        let toast_c = toast_overlay.clone();
        let refresh_dd = refresh_dropdown.clone();
        let load_ui = load_bar_into_ui.clone();
        delete_btn.connect_clicked(move |_| {
            let mut c = cfg_c.borrow_mut();
            if c.bars.len() <= 1 {
                return;
            }
            let idx = sel_c.get().min(c.bars.len() - 1);
            c.bars.remove(idx);
            sync_primary_from_bar0(&mut c);
            let _ = c.save();
            drop(c);

            sel_c.set(idx.saturating_sub(1));
            refresh_dd();
            load_ui();
            send_reload_or_toast(&toast_c, "Deleted bar");
        });
    }

    let header = adw::HeaderBar::builder()
        .title_widget(&bar_controls)
        .build();

    let body_paned = gtk4::Box::new(Orientation::Horizontal, 0);
    body_paned.append(&sidebar_pane);
    body_paned.append(&gtk4::Separator::new(Orientation::Vertical));
    body_paned.append(&stack);

    let toolbar_view = adw::ToolbarView::new();
    toolbar_view.add_top_bar(&header);
    toolbar_view.set_content(Some(&body_paned));
    toast_overlay.set_child(Some(&toolbar_view));

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Drizzle Settings")
        .icon_name("drizzle")
        .default_width(820)
        .default_height(600)
        .content(&toast_overlay)
        .build();

    window.present();
}

fn main() {
    if let Err(err) = run_gui() {
        eprintln!("drizzle-gui: {err}");
        std::process::exit(1);
    }
}
