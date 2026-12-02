use crate::cli;
use crate::config::{
    parse_hex_color, BarConfig, BarFilter, Config, DockPosition, ThemePreset, VisibilityMode,
    WindowGroupingMode,
};
use crate::ipc::{self, IpcCommand};
use adw::prelude::*;
use gtk4::gdk;
use gtk4::glib;
use gtk4::Orientation;
use libadwaita as adw;
use std::cell::RefCell;
use std::rc::Rc;
use tiny_skia::{Pixmap, Transform};

const APP_ID: &str = "org.tattva.drizzle.Settings";

const SVG_APPEARANCE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000000" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="14" rx="4"/><path d="M7 14h10"/><circle cx="8.5" cy="10" r="1.4"/><circle cx="12" cy="10" r="1.4"/><circle cx="15.5" cy="10" r="1.4"/></svg>"##;
const SVG_LAYOUT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000000" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="16" rx="3"/><rect x="7" y="15" width="10" height="2.5" rx="1.25" fill="#000000" stroke="none"/></svg>"##;
const SVG_MOTION: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000000" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 17c3-7 5-10 8-10s5 3 8 10"/><circle cx="12" cy="7" r="2" fill="#000000" stroke="none"/></svg>"##;
const SVG_SYSTEM: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000000" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M12 2v3m0 14v3M4.93 4.93l2.12 2.12m9.9 9.9l2.12 2.12M2 12h3m14 0h3M4.93 19.07l2.12-2.12m9.9-9.9l2.12-2.12"/></svg>"##;
const SVG_APP_ICON: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><defs><linearGradient id="d" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#1e293b"/><stop offset="100%" stop-color="#0f172a"/></linearGradient></defs><rect x="4" y="4" width="56" height="56" rx="15" fill="url(#d)" stroke="#ffffff" stroke-opacity="0.16" stroke-width="1.5"/><rect x="11" y="38" width="42" height="14" rx="7" fill="#ffffff" fill-opacity="0.18" stroke="#ffffff" stroke-opacity="0.45" stroke-width="1.2"/><rect x="17" y="41.5" width="7" height="7" rx="2.2" fill="#ffffff" fill-opacity="0.92"/><rect x="28.5" y="40.5" width="7" height="8" rx="2.2" fill="#60a5fa"/><rect x="40" y="41.5" width="7" height="7" rx="2.2" fill="#ffffff" fill-opacity="0.92"/></svg>"##;
const SVG_REMOVE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>"#;
const SVG_ADD: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg>"#;

fn theme_preview_svg(preset: ThemePreset) -> &'static str {
    match preset {
        ThemePreset::Liquid => r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 36"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#3b82f6"/><stop offset="100%" stop-color="#8b5cf6"/></linearGradient></defs><rect width="64" height="36" rx="8" fill="url(#g)"/><rect x="8" y="16" width="48" height="14" rx="7" fill="#ffffff" fill-opacity="0.22" stroke="#ffffff" stroke-opacity="0.7" stroke-width="1"/><circle cx="20" cy="23" r="3.5" fill="#ffffff" fill-opacity="0.9"/><circle cx="32" cy="23" r="3.5" fill="#ffffff" fill-opacity="0.9"/><circle cx="44" cy="23" r="3.5" fill="#ffffff" fill-opacity="0.9"/></svg>"##,
        ThemePreset::LiquidLight => r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 36"><rect width="64" height="36" rx="8" fill="#cbd5e1"/><rect x="8" y="16" width="48" height="14" rx="7" fill="#ffffff" fill-opacity="0.65" stroke="#ffffff" stroke-width="1.2"/><circle cx="20" cy="23" r="3.5" fill="#0f172a" fill-opacity="0.75"/><circle cx="32" cy="23" r="3.5" fill="#2563eb"/><circle cx="44" cy="23" r="3.5" fill="#0f172a" fill-opacity="0.75"/></svg>"##,
        ThemePreset::LiquidDark => r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 36"><rect width="64" height="36" rx="8" fill="#1e293b"/><rect x="8" y="16" width="48" height="14" rx="7" fill="#0f172a" fill-opacity="0.65" stroke="#ffffff" stroke-opacity="0.4" stroke-width="1"/><circle cx="20" cy="23" r="3.5" fill="#e2e8f0"/><circle cx="32" cy="23" r="3.5" fill="#60a5fa"/><circle cx="44" cy="23" r="3.5" fill="#e2e8f0"/></svg>"##,
        ThemePreset::Blur => r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 36"><rect width="64" height="36" rx="8" fill="#334155"/><rect x="8" y="16" width="48" height="14" rx="7" fill="#1e293b" fill-opacity="0.78" stroke="#94a3b8" stroke-opacity="0.35" stroke-width="1"/><circle cx="20" cy="23" r="3.5" fill="#cbd5e1"/><circle cx="32" cy="23" r="3.5" fill="#cbd5e1"/><circle cx="44" cy="23" r="3.5" fill="#cbd5e1"/></svg>"##,
        ThemePreset::Transparent => r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 36"><rect width="64" height="36" rx="8" fill="#475569" fill-opacity="0.25"/><rect x="8" y="16" width="48" height="14" rx="7" fill="none" stroke="#94a3b8" stroke-dasharray="3 2" stroke-width="1"/><circle cx="20" cy="23" r="3.5" fill="#60a5fa"/><circle cx="32" cy="23" r="3.5" fill="#34d399"/><circle cx="44" cy="23" r="3.5" fill="#f472b6"/></svg>"##,
        ThemePreset::TotalDark => r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 36"><rect width="64" height="36" rx="8" fill="#09090b"/><rect x="8" y="16" width="48" height="14" rx="7" fill="#18181b" stroke="#3f3f46" stroke-width="1"/><circle cx="20" cy="23" r="3.5" fill="#e4e4e7"/><circle cx="32" cy="23" r="3.5" fill="#e4e4e7"/><circle cx="44" cy="23" r="3.5" fill="#e4e4e7"/></svg>"##,
        ThemePreset::TotalLight => r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 36"><rect width="64" height="36" rx="8" fill="#e2e8f0"/><rect x="8" y="16" width="48" height="14" rx="7" fill="#ffffff" stroke="#cbd5e1" stroke-width="1"/><circle cx="20" cy="23" r="3.5" fill="#334155"/><circle cx="32" cy="23" r="3.5" fill="#334155"/><circle cx="44" cy="23" r="3.5" fill="#334155"/></svg>"##,
    }
}

fn position_svg(pos: DockPosition) -> &'static str {
    match pos {
        DockPosition::Bottom => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 36 26" fill="none" stroke="currentColor" stroke-width="1.6"><rect x="2" y="2" width="32" height="22" rx="4"/><rect x="9" y="18" width="18" height="3" rx="1.5" fill="currentColor" stroke="none"/></svg>"#,
        DockPosition::Top => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 36 26" fill="none" stroke="currentColor" stroke-width="1.6"><rect x="2" y="2" width="32" height="22" rx="4"/><rect x="9" y="5" width="18" height="3" rx="1.5" fill="currentColor" stroke="none"/></svg>"#,
        DockPosition::Left => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 36 26" fill="none" stroke="currentColor" stroke-width="1.6"><rect x="2" y="2" width="32" height="22" rx="4"/><rect x="5" y="6" width="3" height="14" rx="1.5" fill="currentColor" stroke="none"/></svg>"#,
        DockPosition::Right => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 36 26" fill="none" stroke="currentColor" stroke-width="1.6"><rect x="2" y="2" width="32" height="22" rx="4"/><rect x="28" y="6" width="3" height="14" rx="1.5" fill="currentColor" stroke="none"/></svg>"#,
    }
}

fn svg_to_paintable(svg_str: &str, width: u32, height: u32, tint_rgba: Option<[u8; 4]>) -> gdk::MemoryTexture {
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

fn is_system_dark() -> bool {
    adw::StyleManager::default().is_dark()
}

fn adaptive_tint() -> [u8; 4] {
    if is_system_dark() {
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
    let _ = std::fs::write(apps.join("drizzle.svg"), SVG_APP_ICON);

    if let Some(display) = gdk::Display::default() {
        let theme = gtk4::IconTheme::for_display(&display);
        theme.add_search_path(&base);
    }
}

pub fn run_gui() -> Result<(), String> {
    let app = adw::Application::builder().application_id(APP_ID).build();

    app.connect_activate(|app| {
        // Respect system Light / Dark mode automatically (Apple HIG Dark Mode guideline)
        adw::StyleManager::default().set_color_scheme(adw::ColorScheme::Default);
        register_custom_icons();
        build_ui(app);
    });

    app.run_with_args::<&str>(&[]);
    Ok(())
}

fn send_ipc_or_toast(toast_overlay: &adw::ToastOverlay, cmd: &IpcCommand, fallback: &str) {
    match ipc::send_command(cmd) {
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

fn build_ui(app: &adw::Application) {
    let cfg = Rc::new(RefCell::new(Config::load()));
    let toast_overlay = adw::ToastOverlay::new();

    let stack = adw::ViewStack::new();
    stack.set_vexpand(true);

    // ------------------------------------------------------------------
    // Pane 1: Appearance
    // ------------------------------------------------------------------
    let appearance_page = adw::PreferencesPage::new();
    let theme_group = adw::PreferencesGroup::builder()
        .title("Dock Material & Theme")
        .description("Changes apply immediately to the running dock.")
        .build();

    let themes = [
        (ThemePreset::Liquid, "Liquid (Compositor)", "Pure transparent capsule for Lniri liquid-glass shaders"),
        (ThemePreset::LiquidLight, "Liquid Glass Light", "Translucent bright glass with specular rim"),
        (ThemePreset::LiquidDark, "Liquid Glass Dark", "Smoked dark glass with subtle edge sheen"),
        (ThemePreset::Blur, "Frosted Blur", "Soft blurred dark backdrop with micro-grain"),
        (ThemePreset::Transparent, "Transparent", "Clear background with optional 1px glass border"),
        (ThemePreset::TotalDark, "Total Dark", "Solid obsidian matte dock"),
        (ThemePreset::TotalLight, "Total Light", "Crisp solid alabaster light dock"),
    ];

    let mut first_radio: Option<gtk4::CheckButton> = None;
    for (preset, title, subtitle) in themes {
        let row = adw::ActionRow::builder()
            .title(title)
            .subtitle(subtitle)
            .activatable(true)
            .build();

        let preview = svg_image(theme_preview_svg(preset), 48, 28, None);
        preview.set_pixel_size(44);
        row.add_prefix(&preview);

        let radio = gtk4::CheckButton::new();
        if let Some(ref group_head) = first_radio {
            radio.set_group(Some(group_head));
        } else {
            first_radio = Some(radio.clone());
        }
        radio.set_active(cfg.borrow().theme == preset);
        radio.set_valign(gtk4::Align::Center);
        row.add_suffix(&radio);
        row.set_activatable_widget(Some(&radio));

        let cfg_c = cfg.clone();
        let toast_c = toast_overlay.clone();
        radio.connect_toggled(move |btn| {
            if !btn.is_active() {
                return;
            }
            let mut c = cfg_c.borrow_mut();
            c.theme = preset;
            let _ = c.save();
            let border = c.transparent_border;
            drop(c);
            if preset == ThemePreset::Transparent {
                send_ipc_or_toast(
                    &toast_c,
                    &IpcCommand::SetTransparent { border },
                    "Saved theme (start dock to preview)",
                );
            } else {
                send_ipc_or_toast(
                    &toast_c,
                    &IpcCommand::SetTheme { theme: preset },
                    "Saved theme (start dock to preview)",
                );
            }
        });

        theme_group.add(&row);
    }

    let border_group = adw::PreferencesGroup::builder()
        .title("Transparent Options")
        .build();
    let border_row = adw::SwitchRow::builder()
        .title("Show 1px Glass Border")
        .subtitle("Applies when using the Transparent theme")
        .active(cfg.borrow().transparent_border)
        .build();
    {
        let cfg_c = cfg.clone();
        let toast_c = toast_overlay.clone();
        border_row.connect_active_notify(move |sw| {
            let border = sw.is_active();
            let mut c = cfg_c.borrow_mut();
            c.transparent_border = border;
            if c.theme == ThemePreset::Transparent {
                let _ = c.save();
                drop(c);
                send_ipc_or_toast(
                    &toast_c,
                    &IpcCommand::SetTransparent { border },
                    "Saved border option",
                );
            } else {
                let _ = c.save();
            }
        });
    }
    border_group.add(&border_row);

    appearance_page.add(&theme_group);
    appearance_page.add(&border_group);

    // ------------------------------------------------------------------
    // Pane 2: Layout (Position & Visibility)
    // ------------------------------------------------------------------
    let layout_page = adw::PreferencesPage::new();
    let pos_group = adw::PreferencesGroup::builder()
        .title("Screen Position")
        .description("Choose which screen edge hosts the dock.")
        .build();

    let positions = [
        (DockPosition::Bottom, "Bottom", "Horizontal dock centered at the bottom edge"),
        (DockPosition::Top, "Top", "Horizontal dock centered at the top edge"),
        (DockPosition::Left, "Left", "Vertical dock centered on the left edge"),
        (DockPosition::Right, "Right", "Vertical dock centered on the right edge"),
    ];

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
        radio.set_active(cfg.borrow().position == pos);
        radio.set_valign(gtk4::Align::Center);
        row.add_suffix(&radio);
        row.set_activatable_widget(Some(&radio));

        let cfg_c = cfg.clone();
        let toast_c = toast_overlay.clone();
        radio.connect_toggled(move |btn| {
            if !btn.is_active() {
                return;
            }
            let mut c = cfg_c.borrow_mut();
            c.position = pos;
            let _ = c.save();
            drop(c);
            send_ipc_or_toast(
                &toast_c,
                &IpcCommand::SetPosition { position: pos },
                "Saved position",
            );
        });
        pos_group.add(&row);
    }

    let vis_group = adw::PreferencesGroup::builder()
        .title("Visibility Mode")
        .build();
    let vis_modes = [
        (VisibilityMode::AlwaysShow, "Always Show", "Keep the dock visible at all times"),
        (VisibilityMode::SmartHide, "Smart Hide", "Hide automatically when a window occupies the active workspace"),
        (VisibilityMode::AutoHide, "Auto Hide", "Slide out of view and reveal on screen-edge hover"),
    ];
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
        radio.set_active(cfg.borrow().visibility == mode);
        radio.set_valign(gtk4::Align::Center);
        row.add_suffix(&radio);
        row.set_activatable_widget(Some(&radio));

        let cfg_c = cfg.clone();
        let toast_c = toast_overlay.clone();
        radio.connect_toggled(move |btn| {
            if !btn.is_active() {
                return;
            }
            let mut c = cfg_c.borrow_mut();
            c.visibility = mode;
            let _ = c.save();
            drop(c);
            send_ipc_or_toast(
                &toast_c,
                &IpcCommand::SetVisibility { mode },
                "Saved visibility",
            );
        });
        vis_group.add(&row);
    }

    let grouping_group = adw::PreferencesGroup::builder()
        .title("Multi-Window Behavior")
        .description("How multiple open windows of the same app are shown in the dock.")
        .build();

    let grouping_modes = [
        (
            WindowGroupingMode::Badge,
            "Badge Count",
            "Group into one icon with a top-right count badge and hover window switcher",
        ),
        (
            WindowGroupingMode::Separate,
            "Separate Icons",
            "Show a separate dock icon for each open window",
        ),
    ];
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
        radio.set_active(cfg.borrow().window_grouping == gmode);
        radio.set_valign(gtk4::Align::Center);
        row.add_suffix(&radio);
        row.set_activatable_widget(Some(&radio));

        let cfg_c = cfg.clone();
        let toast_c = toast_overlay.clone();
        radio.connect_toggled(move |btn| {
            if !btn.is_active() {
                return;
            }
            let mut c = cfg_c.borrow_mut();
            c.window_grouping = gmode;
            let _ = c.save();
            drop(c);
            send_ipc_or_toast(
                &toast_c,
                &IpcCommand::SetGrouping { mode: gmode },
                "Saved grouping mode",
            );
        });
        grouping_group.add(&row);
    }

    let badge_color_row = adw::ActionRow::builder()
        .title("Badge Dot Color")
        .subtitle("Color of the top-right window count badge")
        .build();
    let initial_rgba = parse_hex_color(&cfg.borrow().badge_color).unwrap_or([0.94, 0.27, 0.27, 1.0]);
    #[allow(deprecated)]
    let color_btn = gtk4::ColorButton::with_rgba(&gdk::RGBA::new(
        initial_rgba[0],
        initial_rgba[1],
        initial_rgba[2],
        1.0,
    ));
    color_btn.set_title("Select Badge Color");
    color_btn.set_use_alpha(false);
    color_btn.set_valign(gtk4::Align::Center);
    badge_color_row.add_suffix(&color_btn);
    {
        let cfg_c = cfg.clone();
        let toast_c = toast_overlay.clone();
        #[allow(deprecated)]
        color_btn.connect_rgba_notify(move |btn| {
            let rgba = btn.rgba();
            let hex = format!(
                "#{:02x}{:02x}{:02x}",
                (rgba.red().clamp(0.0, 1.0) * 255.0).round() as u8,
                (rgba.green().clamp(0.0, 1.0) * 255.0).round() as u8,
                (rgba.blue().clamp(0.0, 1.0) * 255.0).round() as u8
            );
            let mut c = cfg_c.borrow_mut();
            if c.badge_color.eq_ignore_ascii_case(&hex) {
                return;
            }
            c.badge_color = hex.clone();
            let _ = c.save();
            drop(c);
            send_ipc_or_toast(
                &toast_c,
                &IpcCommand::SetBadgeColor { color: hex },
                "Saved badge color",
            );
        });
    }
    grouping_group.add(&badge_color_row);

    let bars_group = adw::PreferencesGroup::builder()
        .title("Dock Bars")
        .description("Run multiple independent bars (for example: Bar 1 for pinned apps and Bar 2 for open apps).")
        .build();
    let add_bar_btn = gtk4::Button::with_label("Add Bar");
    add_bar_btn.add_css_class("flat");
    add_bar_btn.set_valign(gtk4::Align::Center);
    bars_group.set_header_suffix(Some(&add_bar_btn));

    let bar_rows: Rc<RefCell<Vec<adw::ExpanderRow>>> = Rc::new(RefCell::new(Vec::new()));
    let rebuild_bars: Rc<dyn Fn()> = {
        let cfg_c = cfg.clone();
        let bg = bars_group.clone();
        let rows_c = bar_rows.clone();
        let toast_c = toast_overlay.clone();

        Rc::new(move || {
            for old in rows_c.borrow_mut().drain(..) {
                bg.remove(&old);
            }
            let list = {
                let c = cfg_c.borrow();
                if c.bars.is_empty() {
                    vec![c.primary_as_bar()]
                } else {
                    c.bars.clone()
                }
            };
            let count = list.len();
            for (idx, bar) in list.into_iter().enumerate() {
                let exp = adw::ExpanderRow::builder()
                    .title(&bar.name)
                    .subtitle(format!(
                        "{} | {} | {}",
                        bar.position.as_str(),
                        bar.filter.as_str(),
                        bar.theme.as_str()
                    ))
                    .build();

                let filter_labels = [
                    "All Apps",
                    "Pinned Only",
                    "Open Apps Only",
                    "Active Workspace",
                ];
                let filter_values = [
                    BarFilter::All,
                    BarFilter::PinnedOnly,
                    BarFilter::OpenOnly,
                    BarFilter::WorkspaceFocused,
                ];
                let filter_model = gtk4::StringList::new(&filter_labels);
                let filter_row = adw::ComboRow::builder()
                    .title("Content Filter")
                    .model(&filter_model)
                    .build();
                let f_sel = filter_values
                    .iter()
                    .position(|f| *f == bar.filter)
                    .unwrap_or(0) as u32;
                filter_row.set_selected(f_sel);

                let pos_labels = ["Bottom", "Top", "Left", "Right"];
                let pos_values = [
                    DockPosition::Bottom,
                    DockPosition::Top,
                    DockPosition::Left,
                    DockPosition::Right,
                ];
                let pos_model = gtk4::StringList::new(&pos_labels);
                let pos_row = adw::ComboRow::builder()
                    .title("Position")
                    .model(&pos_model)
                    .build();
                let p_sel = pos_values
                    .iter()
                    .position(|p| *p == bar.position)
                    .unwrap_or(0) as u32;
                pos_row.set_selected(p_sel);

                let th_labels = [
                    "Liquid",
                    "Liquid Light",
                    "Liquid Dark",
                    "Blur",
                    "Transparent",
                    "Total Dark",
                    "Total Light",
                ];
                let th_values = [
                    ThemePreset::Liquid,
                    ThemePreset::LiquidLight,
                    ThemePreset::LiquidDark,
                    ThemePreset::Blur,
                    ThemePreset::Transparent,
                    ThemePreset::TotalDark,
                    ThemePreset::TotalLight,
                ];
                let th_model = gtk4::StringList::new(&th_labels);
                let th_row = adw::ComboRow::builder()
                    .title("Theme")
                    .model(&th_model)
                    .build();
                let t_sel = th_values
                    .iter()
                    .position(|t| *t == bar.theme)
                    .unwrap_or(0) as u32;
                th_row.set_selected(t_sel);

                {
                    let cfg_cc = cfg_c.clone();
                    let toast_cc = toast_c.clone();
                    filter_row.connect_selected_notify(move |r| {
                        let sel = r.selected() as usize;
                        if let Some(&f) = filter_values.get(sel) {
                            let mut c = cfg_cc.borrow_mut();
                            if c.bars.is_empty() {
                                let primary = c.primary_as_bar();
                                c.bars.push(primary);
                            }
                            if let Some(b) = c.bars.get_mut(idx) {
                                b.filter = f;
                            }
                            if idx == 0 {
                                c.bar_filter = f;
                            }
                            let _ = c.save();
                            drop(c);
                            send_ipc_or_toast(&toast_cc, &IpcCommand::Reload, "Saved bar filter");
                        }
                    });
                }
                {
                    let cfg_cc = cfg_c.clone();
                    let toast_cc = toast_c.clone();
                    pos_row.connect_selected_notify(move |r| {
                        let sel = r.selected() as usize;
                        if let Some(&p) = pos_values.get(sel) {
                            let mut c = cfg_cc.borrow_mut();
                            if c.bars.is_empty() {
                                let primary = c.primary_as_bar();
                                c.bars.push(primary);
                            }
                            if let Some(b) = c.bars.get_mut(idx) {
                                b.position = p;
                            }
                            if idx == 0 {
                                c.position = p;
                            }
                            let _ = c.save();
                            drop(c);
                            send_ipc_or_toast(&toast_cc, &IpcCommand::Reload, "Saved bar position");
                        }
                    });
                }
                {
                    let cfg_cc = cfg_c.clone();
                    let toast_cc = toast_c.clone();
                    th_row.connect_selected_notify(move |r| {
                        let sel = r.selected() as usize;
                        if let Some(&t) = th_values.get(sel) {
                            let mut c = cfg_cc.borrow_mut();
                            if c.bars.is_empty() {
                                let primary = c.primary_as_bar();
                                c.bars.push(primary);
                            }
                            if let Some(b) = c.bars.get_mut(idx) {
                                b.theme = t;
                            }
                            if idx == 0 {
                                c.theme = t;
                            }
                            let _ = c.save();
                            drop(c);
                            send_ipc_or_toast(&toast_cc, &IpcCommand::Reload, "Saved bar theme");
                        }
                    });
                }

                exp.add_row(&filter_row);
                exp.add_row(&pos_row);
                exp.add_row(&th_row);

                if count > 1 {
                    let rm_btn = gtk4::Button::new();
                    rm_btn.set_child(Some(&svg_image(SVG_REMOVE, 14, 14, Some(adaptive_tint()))));
                    rm_btn.add_css_class("flat");
                    rm_btn.set_valign(gtk4::Align::Center);
                    rm_btn.set_tooltip_text(Some("Remove Bar"));
                    exp.add_suffix(&rm_btn);

                    let cfg_cc = cfg_c.clone();
                    let toast_cc = toast_c.clone();
                    let bg_c = bg.clone();
                    let exp_c = exp.clone();
                    rm_btn.connect_clicked(move |_| {
                        let mut c = cfg_cc.borrow_mut();
                        if idx < c.bars.len() {
                            c.bars.remove(idx);
                            let _ = c.save();
                        }
                        drop(c);
                        bg_c.remove(&exp_c);
                        send_ipc_or_toast(&toast_cc, &IpcCommand::Reload, "Removed bar");
                    });
                }

                bg.add(&exp);
                rows_c.borrow_mut().push(exp);
            }
        })
    };
    rebuild_bars();

    {
        let cfg_c = cfg.clone();
        let toast_c = toast_overlay.clone();
        let rebuild_c = rebuild_bars.clone();
        add_bar_btn.connect_clicked(move |_| {
            let mut c = cfg_c.borrow_mut();
            if c.bars.is_empty() {
                let primary = c.primary_as_bar();
                c.bars.push(primary);
            }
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
            new_bar.theme = ThemePreset::LiquidDark;
            c.bars.push(new_bar);
            let _ = c.save();
            drop(c);
            rebuild_c();
            send_ipc_or_toast(&toast_c, &IpcCommand::Reload, "Added new dock bar");
        });
    }

    layout_page.add(&bars_group);
    layout_page.add(&pos_group);
    layout_page.add(&vis_group);
    layout_page.add(&grouping_group);

    // ------------------------------------------------------------------
    // Pane 3: Motion & Icons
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
    size_scale.set_value(cfg.borrow().icon_size as f64);
    size_scale.set_size_request(200, -1);
    size_scale.set_draw_value(true);
    size_scale.set_value_pos(gtk4::PositionType::Left);
    size_scale.set_valign(gtk4::Align::Center);
    size_row.add_suffix(&size_scale);
    {
        let cfg_c = cfg.clone();
        let toast_c = toast_overlay.clone();
        size_scale.connect_value_changed(move |sc| {
            let px = sc.value() as f32;
            let mut c = cfg_c.borrow_mut();
            c.icon_size = px;
            let _ = c.save();
            drop(c);
            send_ipc_or_toast(&toast_c, &IpcCommand::SetIconSize { size: px }, "Saved icon size");
        });
    }
    size_group.add(&size_row);

    let mag_switch = adw::SwitchRow::builder()
        .title("Hover Magnification")
        .subtitle("Smooth Gaussian scale wave across neighboring icons")
        .active(cfg.borrow().magnification_enabled)
        .build();
    let mag_scale_row = adw::ActionRow::builder()
        .title("Magnification Factor")
        .subtitle("1.0x to 2.2x")
        .build();
    let mag_scale = gtk4::Scale::with_range(Orientation::Horizontal, 1.0, 2.2, 0.05);
    mag_scale.set_value(cfg.borrow().magnification_scale as f64);
    mag_scale.set_size_request(200, -1);
    mag_scale.set_draw_value(true);
    mag_scale.set_value_pos(gtk4::PositionType::Left);
    mag_scale.set_valign(gtk4::Align::Center);
    mag_scale_row.add_suffix(&mag_scale);

    {
        let cfg_c = cfg.clone();
        let toast_c = toast_overlay.clone();
        mag_switch.connect_active_notify(move |sw| {
            let enabled = sw.is_active();
            let mut c = cfg_c.borrow_mut();
            c.magnification_enabled = enabled;
            let scale = Some(c.magnification_scale);
            let _ = c.save();
            drop(c);
            send_ipc_or_toast(
                &toast_c,
                &IpcCommand::SetMagnification { enabled, scale },
                "Saved magnification",
            );
        });
    }
    {
        let cfg_c = cfg.clone();
        let toast_c = toast_overlay.clone();
        mag_scale.connect_value_changed(move |sc| {
            let factor = sc.value() as f32;
            let mut c = cfg_c.borrow_mut();
            c.magnification_scale = factor;
            let enabled = c.magnification_enabled;
            let _ = c.save();
            drop(c);
            send_ipc_or_toast(
                &toast_c,
                &IpcCommand::SetMagnification {
                    enabled,
                    scale: Some(factor),
                },
                "Saved magnification scale",
            );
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
        .active(cfg.borrow().bounce_enabled)
        .build();
    {
        let cfg_c = cfg.clone();
        let toast_c = toast_overlay.clone();
        bounce_switch.connect_active_notify(move |sw| {
            let enabled = sw.is_active();
            let mut c = cfg_c.borrow_mut();
            c.bounce_enabled = enabled;
            let _ = c.save();
            drop(c);
            send_ipc_or_toast(&toast_c, &IpcCommand::SetBounce { enabled }, "Saved bounce");
        });
    }

    let speed_row = adw::ActionRow::builder()
        .title("Animation Speed")
        .subtitle("0.25x (slow) to 3.0x (snappy)")
        .build();
    let speed_scale = gtk4::Scale::with_range(Orientation::Horizontal, 0.25, 3.0, 0.05);
    speed_scale.set_value(cfg.borrow().animation_speed as f64);
    speed_scale.set_size_request(200, -1);
    speed_scale.set_draw_value(true);
    speed_scale.set_value_pos(gtk4::PositionType::Left);
    speed_scale.set_valign(gtk4::Align::Center);
    speed_row.add_suffix(&speed_scale);
    {
        let cfg_c = cfg.clone();
        let toast_c = toast_overlay.clone();
        speed_scale.connect_value_changed(move |sc| {
            let speed = sc.value() as f32;
            let mut c = cfg_c.borrow_mut();
            c.animation_speed = speed;
            let _ = c.save();
            drop(c);
            send_ipc_or_toast(
                &toast_c,
                &IpcCommand::SetAnimationSpeed { speed },
                "Saved animation speed",
            );
        });
    }

    anim_group.add(&bounce_switch);
    anim_group.add(&speed_row);
    motion_page.add(&size_group);
    motion_page.add(&anim_group);

    // ------------------------------------------------------------------
    // Pane 4: System (Service & Pinned Apps)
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
        start_btn.connect_clicked(move |_| {
            match cli::start_service_cmd(false) {
                Ok(msg) => {
                    sr.set_subtitle("Running");
                    to.add_toast(adw::Toast::new(&msg));
                }
                Err(e) => to.add_toast(adw::Toast::new(&e)),
            }
        });
    }
    {
        let sr = status_row.clone();
        let to = toast_overlay.clone();
        restart_btn.connect_clicked(move |_| {
            match cli::restart_service_cmd() {
                Ok(msg) => {
                    sr.set_subtitle("Running");
                    to.add_toast(adw::Toast::new(&msg));
                }
                Err(e) => to.add_toast(adw::Toast::new(&e)),
            }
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

    let pins_group = adw::PreferencesGroup::builder()
        .title("Pinned Applications")
        .description("Add or remove app IDs pinned to the dock.")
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
    let rebuild_pins: Rc<dyn Fn()> = {
        let cfg_c = cfg.clone();
        let pins_g = pins_group.clone();
        let pin_rows_c = pin_rows.clone();
        let toast_c = toast_overlay.clone();

        Rc::new(move || {
            for old in pin_rows_c.borrow_mut().drain(..) {
                pins_g.remove(&old);
            }
            let apps = cfg_c.borrow().pinned_apps.clone();
            for app_id in apps {
                let row = adw::ActionRow::builder().title(&app_id).build();
                let rm_btn = gtk4::Button::new();
                rm_btn.set_child(Some(&svg_image(SVG_REMOVE, 14, 14, Some(adaptive_tint()))));
                rm_btn.set_valign(gtk4::Align::Center);
                rm_btn.add_css_class("flat");
                rm_btn.set_tooltip_text(Some("Unpin"));
                row.add_suffix(&rm_btn);

                let app_id_c = app_id.clone();
                let cfg_cc = cfg_c.clone();
                let toast_cc = toast_c.clone();
                let pins_gg = pins_g.clone();
                let row_c = row.clone();
                rm_btn.connect_clicked(move |_| {
                    let mut c = cfg_cc.borrow_mut();
                    c.pinned_apps.retain(|p| !p.eq_ignore_ascii_case(&app_id_c));
                    let _ = c.save();
                    drop(c);
                    pins_gg.remove(&row_c);
                    send_ipc_or_toast(
                        &toast_cc,
                        &IpcCommand::Unpin {
                            app_id: app_id_c.clone(),
                        },
                        "Unpinned app",
                    );
                });

                pins_g.add(&row);
                pin_rows_c.borrow_mut().push(row);
            }
        })
    };
    rebuild_pins();

    {
        let entry_c = add_pin_row.clone();
        let cfg_c = cfg.clone();
        let toast_c = toast_overlay.clone();
        let rebuild_c = rebuild_pins.clone();
        add_pin_btn.connect_clicked(move |_| {
            let app_id = entry_c.text().trim().to_string();
            if app_id.is_empty() {
                return;
            }
            let mut c = cfg_c.borrow_mut();
            if !c.pinned_apps.iter().any(|p| p.eq_ignore_ascii_case(&app_id)) {
                c.pinned_apps.push(app_id.clone());
                let _ = c.save();
            }
            drop(c);
            entry_c.set_text("");
            rebuild_c();
            send_ipc_or_toast(&toast_c, &IpcCommand::Pin { app_id }, "Pinned app");
        });
    }

    system_page.add(&service_group);
    system_page.add(&pins_group);

    // ------------------------------------------------------------------
    // ViewStack + HeaderBar ViewSwitcher (macOS Settings style)
    // ------------------------------------------------------------------
    stack.add_titled_with_icon(
        &appearance_page,
        Some("appearance"),
        "Appearance",
        "drizzle-appearance-symbolic",
    );
    stack.add_titled_with_icon(
        &layout_page,
        Some("layout"),
        "Layout",
        "drizzle-layout-symbolic",
    );
    stack.add_titled_with_icon(
        &motion_page,
        Some("motion"),
        "Motion",
        "drizzle-motion-symbolic",
    );
    stack.add_titled_with_icon(
        &system_page,
        Some("system"),
        "System",
        "drizzle-system-symbolic",
    );

    let switcher = adw::ViewSwitcher::builder()
        .stack(&stack)
        .policy(adw::ViewSwitcherPolicy::Wide)
        .build();

    let header = adw::HeaderBar::builder()
        .title_widget(&switcher)
        .build();
    let app_icon = svg_image(SVG_APP_ICON, 22, 22, None);
    app_icon.set_margin_start(6);
    header.pack_start(&app_icon);

    let toolbar_view = adw::ToolbarView::new();
    toolbar_view.add_top_bar(&header);
    toolbar_view.set_content(Some(&stack));
    toast_overlay.set_child(Some(&toolbar_view));

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Drizzle Settings")
        .icon_name("drizzle")
        .default_width(680)
        .default_height(540)
        .content(&toast_overlay)
        .build();

    window.present();
}
