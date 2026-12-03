use crate::animation::{damp, gaussian_magnify, launch_bounce_offset, Spring};
use crate::config::{
    parse_hex_color, AppletKind, BarAlignment, BarFilter, Config, DockPosition, GlassIconMode,
    LiquidGlassParams, ThemePreset, VisibilityMode, WindowGroupingMode,
};
use crate::desktop::DesktopIndex;
use crate::icons::{IconImage, IconLoader};
use crate::niri::{self, NiriEvent, NiriWindow, NiriWorkspace};
use crate::renderer::Renderer;
use std::collections::HashMap;
use std::time::{Duration, Instant};

const PILL_PAD_MAIN: f32 = 14.0;
const PILL_PAD_CROSS: f32 = 9.0;
const SHADOW_PAD: f32 = 16.0;
const DIVIDER_GAP: f32 = 14.0;
const BOUNCE_DURATION: f32 = 0.85;

#[derive(Debug, Clone)]
pub struct DockItem {
    pub app_id: String,
    pub display_name: String,
    pub icon_key: String,
    pub exec: Vec<String>,
    pub pinned: bool,
    pub window_ids: Vec<u64>,
    pub is_focused: bool,
    pub scale: f32,
    pub center_axis: f32,
    pub draw_x: f32,
    pub draw_y: f32,
    pub bounce_start: Option<Instant>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    LaunchOrNewWindow,
    TogglePin,
    MovePrev,
    MoveNext,
    CloseWindow,
}

#[derive(Debug, Clone)]
pub struct DragState {
    pub app_id: String,
    pub start_axis: f32,
    pub active: bool,
}

#[derive(Debug, Clone)]
pub struct ContextMenu {
    pub app_id: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub items: Vec<(String, MenuAction)>,
    pub hovered_idx: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct SwitcherEntry {
    pub window_id: u64,
    pub title: String,
    pub is_focused: bool,
}

#[derive(Debug, Clone)]
pub struct WindowSwitcher {
    pub app_id: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub entries: Vec<SwitcherEntry>,
    pub hovered_row: Option<usize>,
    pub hovered_close: Option<usize>,
}

pub struct DockState {
    pub config: Config,
    pub desktop: DesktopIndex,
    pub icons: IconLoader,
    pub loaded_icons: HashMap<String, IconImage>,
    pub items: Vec<DockItem>,
    pub windows: Vec<NiriWindow>,
    pub workspaces: Vec<NiriWorkspace>,

    pub surface_width: f32,
    pub surface_height: f32,
    pub pointer_x: f32,
    pub pointer_y: f32,
    pub pointer_inside: bool,
    pub hovered_index: Option<usize>,

    pub pill_rect: [f32; 4],
    pub pill_length_smoothed: f32,
    pub hide_spring: Spring,
    pub tooltip_alpha: f32,
    pub tooltip_axis: f32,
    pub context_menu: Option<ContextMenu>,
    pub window_switcher: Option<WindowSwitcher>,
    pub drag_state: Option<DragState>,
    pub applet_rects: Vec<(AppletKind, [f32; 4])>,
    pub hovered_applet: Option<AppletKind>,
    pub clock_24h: bool,
    pub last_applet_poll: Instant,
    pub cached_clock: String,
    pub cached_cpu_pct: u8,
    pub cached_ram_pct: u8,
    pub prev_cpu_idle: u64,
    pub prev_cpu_total: u64,

    pub last_tick: Instant,
    pub animating: bool,
}

impl DockState {
    pub fn new(mut config: Config) -> Self {
        let desktop = DesktopIndex::load();
        if config.pinned_apps.is_empty() {
            config.pinned_apps = desktop.suggest_default_pins();
            let _ = config.save();
        }
        let windows = niri::query_windows();
        let workspaces = niri::query_workspaces();

        let mut state = Self {
            config,
            desktop,
            icons: IconLoader::new(),
            loaded_icons: HashMap::new(),
            items: Vec::new(),
            windows,
            workspaces,
            surface_width: 1280.0,
            surface_height: 300.0,
            pointer_x: -1000.0,
            pointer_y: -1000.0,
            pointer_inside: false,
            hovered_index: None,
            pill_rect: [0.0; 4],
            pill_length_smoothed: 0.0,
            hide_spring: Spring::new(0.0),
            tooltip_alpha: 0.0,
            tooltip_axis: 0.0,
            context_menu: None,
            window_switcher: None,
            drag_state: None,
            applet_rects: Vec::new(),
            hovered_applet: None,
            clock_24h: true,
            last_applet_poll: Instant::now() - Duration::from_secs(10),
            cached_clock: "00:00".to_string(),
            cached_cpu_pct: 0,
            cached_ram_pct: 0,
            prev_cpu_idle: 0,
            prev_cpu_total: 0,
            last_tick: Instant::now(),
            animating: true,
        };
        state.rebuild_items();
        state.tick();
        if state.config.theme.is_compositor_glass() {
            let (w, h) = state.desired_surface_size();
            state.surface_width = w as f32;
            state.surface_height = h as f32;
            state.tick();
        }
        state
    }

    pub fn new_without_default_pins(config: Config) -> Self {
        let desktop = DesktopIndex::load();
        let windows = niri::query_windows();
        let workspaces = niri::query_workspaces();

        let mut state = Self {
            config,
            desktop,
            icons: IconLoader::new(),
            loaded_icons: HashMap::new(),
            items: Vec::new(),
            windows,
            workspaces,
            surface_width: 1280.0,
            surface_height: 300.0,
            pointer_x: -1000.0,
            pointer_y: -1000.0,
            pointer_inside: false,
            hovered_index: None,
            pill_rect: [0.0; 4],
            pill_length_smoothed: 0.0,
            hide_spring: Spring::new(0.0),
            tooltip_alpha: 0.0,
            tooltip_axis: 0.0,
            context_menu: None,
            window_switcher: None,
            drag_state: None,
            applet_rects: Vec::new(),
            hovered_applet: None,
            clock_24h: true,
            last_applet_poll: Instant::now() - Duration::from_secs(10),
            cached_clock: "00:00".to_string(),
            cached_cpu_pct: 0,
            cached_ram_pct: 0,
            prev_cpu_idle: 0,
            prev_cpu_total: 0,
            last_tick: Instant::now(),
            animating: true,
        };
        state.rebuild_items();
        state.tick();
        if state.config.theme.is_compositor_glass() {
            let (w, h) = state.desired_surface_size();
            state.surface_width = w as f32;
            state.surface_height = h as f32;
            state.tick();
        }
        state
    }

    pub fn handle_niri_event(&mut self, event: NiriEvent) {
        match event {
            NiriEvent::WindowsChanged(w) => self.windows = w,
            NiriEvent::WindowOpenedOrChanged(win) => {
                if let Some(existing) = self.windows.iter_mut().find(|w| w.id == win.id) {
                    *existing = win;
                } else {
                    self.windows.push(win);
                }
            }
            NiriEvent::WindowClosed(id) => {
                self.windows.retain(|w| w.id != id);
            }
            NiriEvent::WindowFocusChanged(focused_id) => {
                for w in &mut self.windows {
                    w.is_focused = Some(w.id) == focused_id;
                }
            }
            NiriEvent::WorkspacesChanged(ws) => self.workspaces = ws,
            NiriEvent::WorkspaceActivated { id, focused } => {
                let target_output = self
                    .workspaces
                    .iter()
                    .find(|w| w.id == id)
                    .and_then(|w| w.output.clone());
                for ws in &mut self.workspaces {
                    if ws.id == id {
                        ws.is_active = true;
                        ws.is_focused = focused;
                    } else {
                        if target_output.is_none() || ws.output == target_output {
                            ws.is_active = false;
                        }
                        if focused {
                            ws.is_focused = false;
                        }
                    }
                }
            }
        }
        self.rebuild_items();
        self.animating = true;
    }

    pub fn rebuild_items(&mut self) {
        let prev_scales: HashMap<String, f32> = self
            .items
            .iter()
            .map(|i| (i.app_id.to_ascii_lowercase(), i.scale))
            .collect();
        let prev_bounces: HashMap<String, Option<Instant>> = self
            .items
            .iter()
            .map(|i| (i.app_id.to_ascii_lowercase(), i.bounce_start))
            .collect();

        let ws_idx_map: HashMap<u64, u8> = self.workspaces.iter().map(|ws| (ws.id, ws.idx)).collect();
        let active_ws_ids: Vec<u64> = self
            .workspaces
            .iter()
            .filter(|ws| ws.is_active || ws.is_focused)
            .map(|ws| ws.id)
            .collect();

        let mut sorted_windows: Vec<NiriWindow> = self
            .windows
            .iter()
            .filter(|w| {
                if self.config.bar_filter == BarFilter::WorkspaceFocused && !active_ws_ids.is_empty()
                {
                    w.workspace_id
                        .map(|id| active_ws_ids.contains(&id))
                        .unwrap_or(false)
                } else {
                    true
                }
            })
            .cloned()
            .collect();
        sorted_windows.sort_by_key(|w| {
            let ws_idx = w
                .workspace_id
                .and_then(|id| ws_idx_map.get(&id).copied())
                .unwrap_or(u8::MAX);
            let pos = w
                .layout
                .pos_in_scrolling_layout
                .unwrap_or([usize::MAX, usize::MAX]);
            (ws_idx, pos[0], pos[1], w.id)
        });

        let pinned_apps = self.config.pinned_apps.clone();
        let include_open = !matches!(self.config.bar_filter, BarFilter::PinnedOnly);
        let include_pinned_unopened = !matches!(
            self.config.bar_filter,
            BarFilter::OpenOnly | BarFilter::WorkspaceFocused
        );

        let mut grouped: HashMap<String, Vec<(u64, bool)>> = HashMap::new();
        let mut order_running: Vec<String> = Vec::new();
        for w in &sorted_windows {
            let Some(app_id) = w.app_id.as_ref().filter(|s| !s.is_empty()) else {
                continue;
            };
            let key = app_id.to_ascii_lowercase();
            if !grouped.contains_key(&key) {
                order_running.push(app_id.clone());
            }
            grouped.entry(key).or_default().push((w.id, w.is_focused));
        }

        let mut new_items = Vec::new();
        let mut seen_keys = Vec::new();
        order_running.sort_by_key(|id| {
            pinned_apps
                .iter()
                .position(|p| p.eq_ignore_ascii_case(id))
                .unwrap_or(usize::MAX)
        });

        if include_open {
            match self.config.window_grouping {
                WindowGroupingMode::Badge => {
                    for app_id in order_running {
                        let key = app_id.to_ascii_lowercase();
                        if seen_keys.contains(&key) {
                            continue;
                        }
                        seen_keys.push(key.clone());
                        let is_pinned = pinned_apps.iter().any(|p| p.eq_ignore_ascii_case(&app_id));
                        let item = self.make_item(
                            &app_id,
                            is_pinned,
                            grouped.get(&key).map(|v| v.as_slice()).unwrap_or(&[]),
                            prev_scales.get(&key).copied().unwrap_or(1.0),
                            prev_bounces.get(&key).copied().flatten(),
                        );
                        new_items.push(item);
                    }
                }
                WindowGroupingMode::Separate => {
                    for w in &sorted_windows {
                        let Some(app_id) = w.app_id.as_ref().filter(|s| !s.is_empty()) else {
                            continue;
                        };
                        let key = app_id.to_ascii_lowercase();
                        seen_keys.push(key.clone());
                        let is_pinned = pinned_apps.iter().any(|p| p.eq_ignore_ascii_case(app_id));
                        let mut item = self.make_item(
                            app_id,
                            is_pinned,
                            &[(w.id, w.is_focused)],
                            prev_scales.get(&key).copied().unwrap_or(1.0),
                            prev_bounces.get(&key).copied().flatten(),
                        );
                        if let Some(title) = w.title.as_ref().filter(|t| !t.trim().is_empty()) {
                            item.display_name = truncate_label(title, 28);
                        }
                        new_items.push(item);
                    }
                }
            }
        }

        // Pinned apps (either all pinned apps in PinnedOnly, or unopened pinned apps in All)
        if include_pinned_unopened {
            for pinned_id in &pinned_apps {
                let key = pinned_id.to_ascii_lowercase();
                if seen_keys.contains(&key) {
                    continue;
                }
                seen_keys.push(key.clone());
                let wins = grouped.get(&key).map(|v| v.as_slice()).unwrap_or(&[]);
                let item = self.make_item(
                    pinned_id,
                    true,
                    wins,
                    prev_scales.get(&key).copied().unwrap_or(1.0),
                    prev_bounces.get(&key).copied().flatten(),
                );
                new_items.push(item);
            }
        }

        self.items = new_items;
    }

    fn make_item(
        &mut self,
        app_id: &str,
        pinned: bool,
        wins: &[(u64, bool)],
        scale: f32,
        bounce_start: Option<Instant>,
    ) -> DockItem {
        let entry = self.desktop.resolve(app_id).cloned();
        let display_name = entry
            .as_ref()
            .map(|e| e.name.clone())
            .unwrap_or_else(|| app_id.to_string());
        let icon_name = entry.as_ref().and_then(|e| e.icon.clone());
        let exec = entry
            .as_ref()
            .map(|e| e.exec.clone())
            .filter(|e| !e.is_empty())
            .unwrap_or_else(|| vec![app_id.to_string()]);
        let icon_key = format!(
            "{}::{}",
            app_id.to_ascii_lowercase(),
            icon_name.as_deref().unwrap_or("")
        );

        if !self.loaded_icons.contains_key(&icon_key) {
            let img = self.icons.load_icon(icon_name.as_deref(), app_id);
            self.loaded_icons.insert(icon_key.clone(), img);
        }

        DockItem {
            app_id: app_id.to_string(),
            display_name,
            icon_key,
            exec,
            pinned,
            window_ids: wins.iter().map(|(id, _)| *id).collect(),
            is_focused: wins.iter().any(|(_, focused)| *focused),
            scale,
            center_axis: 0.0,
            draw_x: 0.0,
            draw_y: 0.0,
            bounce_start,
        }
    }

    pub fn should_hide(&self) -> bool {
        if self.pointer_inside || self.context_menu.is_some() || self.window_switcher.is_some() {
            return false;
        }
        match self.config.visibility {
            VisibilityMode::AlwaysShow => false,
            VisibilityMode::AutoHide => true,
            VisibilityMode::SmartHide => {
                let active_ws_ids: Vec<u64> = self
                    .workspaces
                    .iter()
                    .filter(|ws| ws.is_active || ws.is_focused)
                    .map(|ws| ws.id)
                    .collect();
                if active_ws_ids.is_empty() {
                    return !self.windows.is_empty();
                }
                self.windows.iter().any(|w| {
                    w.workspace_id
                        .map(|ws_id| active_ws_ids.contains(&ws_id))
                        .unwrap_or(false)
                })
            }
        }
    }

    fn applet_axis_len(&self, kind: AppletKind, vertical: bool) -> f32 {
        let icon_size = self.config.icon_size;
        if vertical {
            match kind {
                AppletKind::AppLauncher => icon_size * 0.85,
                AppletKind::Clock => icon_size * 0.72,
                AppletKind::SystemMonitor => icon_size * 0.90,
            }
        } else {
            match kind {
                AppletKind::AppLauncher => icon_size * 0.90,
                AppletKind::Clock => icon_size * 1.45,
                AppletKind::SystemMonitor => icon_size * 2.15,
            }
        }
    }

    fn total_applets_len(&self, vertical: bool) -> f32 {
        if self.config.applets.is_empty() {
            return 0.0;
        }
        let spacing = self.config.icon_spacing * 0.75;
        let mut total = if self.items.is_empty() {
            0.0
        } else {
            DIVIDER_GAP
        };
        for (i, &kind) in self.config.applets.iter().enumerate() {
            total += self.applet_axis_len(kind, vertical);
            if i + 1 < self.config.applets.len() {
                total += spacing;
            }
        }
        total
    }

    fn poll_applet_stats(&mut self) {
        if self.config.applets.is_empty() {
            return;
        }
        if self.last_applet_poll.elapsed() < Duration::from_secs(1) {
            return;
        }
        self.last_applet_poll = Instant::now();

        if self.config.applets.contains(&AppletKind::Clock) {
            let fmt = if self.clock_24h { "+%H:%M" } else { "+%I:%M %p" };
            if let Ok(out) = std::process::Command::new("date").arg(fmt).output() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !s.is_empty() {
                    self.cached_clock = s;
                }
            }
        }

        if self.config.applets.contains(&AppletKind::SystemMonitor) {
            if let Ok(stat) = std::fs::read_to_string("/proc/stat") {
                if let Some(cpu_line) = stat.lines().next() {
                    let nums: Vec<u64> = cpu_line
                        .split_whitespace()
                        .skip(1)
                        .filter_map(|v| v.parse::<u64>().ok())
                        .collect();
                    if nums.len() >= 4 {
                        let idle = nums[3] + nums.get(4).copied().unwrap_or(0);
                        let total: u64 = nums.iter().sum();
                        let d_idle = idle.saturating_sub(self.prev_cpu_idle);
                        let d_total = total.saturating_sub(self.prev_cpu_total);
                        if d_total > 0 && self.prev_cpu_total > 0 {
                            let busy = d_total.saturating_sub(d_idle);
                            self.cached_cpu_pct = ((busy * 100) / d_total).min(100) as u8;
                        }
                        self.prev_cpu_idle = idle;
                        self.prev_cpu_total = total;
                    }
                }
            }
            if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") {
                let mut total_kb = 0u64;
                let mut avail_kb = 0u64;
                for line in meminfo.lines() {
                    if let Some(rest) = line.strip_prefix("MemTotal:") {
                        total_kb = rest.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0);
                    } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                        avail_kb = rest.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0);
                    }
                }
                if total_kb > 0 {
                    let used = total_kb.saturating_sub(avail_kb);
                    self.cached_ram_pct = ((used * 100) / total_kb).min(100) as u8;
                }
            }
        }
    }

    pub fn exact_pill_length(&self) -> f32 {
        if self.items.is_empty() && self.config.applets.is_empty() {
            return 80.0;
        }
        let mut total = PILL_PAD_MAIN * 2.0;
        let mut saw_open = false;
        let mut has_div = false;
        let n = self.items.len();
        for (i, item) in self.items.iter().enumerate() {
            if !item.window_ids.is_empty() {
                saw_open = true;
            } else if saw_open && !has_div {
                has_div = true;
                total += DIVIDER_GAP;
            }
            total += self.config.icon_size;
            if i + 1 < n {
                total += self.config.icon_spacing;
            }
        }
        total + self.total_applets_len(self.config.position.is_vertical())
    }

    /// Computes the ideal LayerSurface `(width, height)` for the current mode.
    /// In compositor-glass mode (`Liquid`), the surface tightly hugs the pill
    /// so `lniri`'s `layer-rule` wraps the exact dock capsule without resizing every frame.
    pub fn desired_surface_size(&self) -> (u32, u32) {
        let vertical = self.config.position.is_vertical();
        if self.config.theme.is_compositor_glass() {
            let mag_pad = if self.config.magnification_enabled {
                32.0
            } else {
                0.0
            };
            let cross_scale = if self.config.magnification_enabled {
                self.config.magnification_scale.min(1.26)
            } else {
                1.0
            };
            let pill_len = (self.exact_pill_length() + mag_pad).ceil() as u32;
            let pill_cross = (self.config.icon_size * cross_scale + PILL_PAD_CROSS * 2.0).ceil() as u32;
            if vertical {
                (pill_cross.max(48), pill_len.max(64))
            } else {
                (pill_len.max(64), pill_cross.max(48))
            }
        } else if vertical {
            (300, 720)
        } else {
            (1280, 300)
        }
    }

    /// Computes the edge margin for `layer.set_margin(...)` in compositor-glass mode
    /// (including auto-hide slide offset, leaving 2px at the edge to re-open on hover).
    pub fn desired_edge_margin(&self) -> i32 {
        if !self.config.theme.is_compositor_glass() {
            return 0;
        }
        let cross_scale = if self.config.magnification_enabled {
            self.config.magnification_scale.min(1.26)
        } else {
            1.0
        };
        let pill_cross = self.config.icon_size * cross_scale + PILL_PAD_CROSS * 2.0;
        let hidden_shift = pill_cross + self.config.bottom_margin - 6.0;
        let slide = self.hide_spring.value * hidden_shift;
        (self.config.bottom_margin - slide).round() as i32
    }

    pub fn tick(&mut self) -> bool {
        let now = Instant::now();
        let dt = (now - self.last_tick).as_secs_f32().clamp(0.001, 0.05);
        self.last_tick = now;
        self.poll_applet_stats();

        let speed = self.config.animation_speed;
        let hide_target = if self.should_hide() { 1.0 } else { 0.0 };
        let mut active = self.hide_spring.step(hide_target, 16.0 * speed, dt);

        let pos = self.config.position;
        let vertical = pos.is_vertical();
        let tight = self.config.theme.is_compositor_glass();

        let icon_size = self.config.icon_size;
        let spacing = self.config.icon_spacing;
        let pill_cross = if tight {
            if vertical {
                self.surface_width
            } else {
                self.surface_height
            }
        } else {
            icon_size + PILL_PAD_CROSS * 2.0
        };

        let main_len_surface = if vertical {
            self.surface_height
        } else {
            self.surface_width
        };
        let pointer_main = if vertical {
            self.pointer_y
        } else {
            self.pointer_x
        };

        let in_mag_zone = if tight {
            self.pointer_inside && self.hide_spring.value < 0.35
        } else {
            let cross_dist = match pos {
                DockPosition::Bottom => self.surface_height - self.pointer_y,
                DockPosition::Top => self.pointer_y,
                DockPosition::Left => self.pointer_x,
                DockPosition::Right => self.surface_width - self.pointer_x,
            };
            self.pointer_inside
                && self.hide_spring.value < 0.35
                && cross_dist <= (self.config.bottom_margin + pill_cross + icon_size * 0.9)
        };

        let mag_enabled = self.config.magnification_enabled;
        let max_mag_scale = if tight {
            self.config.magnification_scale.min(1.26)
        } else {
            self.config.magnification_scale
        };

        let mut total_len = PILL_PAD_MAIN * 2.0;
        let mut has_divider = false;
        let mut saw_open = false;
        let item_count = self.items.len();

        let mut approx_axis =
            main_len_surface * 0.5 - self.pill_length_smoothed * 0.5 + PILL_PAD_MAIN;
        for (idx, item) in self.items.iter_mut().enumerate() {
            if !item.window_ids.is_empty() {
                saw_open = true;
            } else if saw_open && !has_divider {
                has_divider = true;
                approx_axis += DIVIDER_GAP;
                total_len += DIVIDER_GAP;
            }

            let target_scale = if in_mag_zone && mag_enabled {
                let item_c = if item.center_axis > 1.0 {
                    item.center_axis
                } else {
                    approx_axis + icon_size * 0.5
                };
                gaussian_magnify(
                    (pointer_main - item_c).abs(),
                    max_mag_scale,
                    self.config.magnification_radius,
                )
            } else {
                1.0
            };

            let next_scale = damp(item.scale, target_scale, 18.0 * speed, dt);
            if (next_scale - item.scale).abs() > 0.0005 {
                active = true;
            }
            item.scale = next_scale;

            let w = icon_size * item.scale;
            total_len += w;
            if idx + 1 < item_count {
                total_len += spacing;
            }
            approx_axis += w + spacing;
        }

        if self.items.is_empty() && self.config.applets.is_empty() {
            total_len = 80.0;
        }
        total_len += self.total_applets_len(vertical);

        if self.pill_length_smoothed < 1.0 {
            self.pill_length_smoothed = total_len;
        } else {
            let next_pl = damp(self.pill_length_smoothed, total_len, 20.0 * speed, dt);
            if (next_pl - self.pill_length_smoothed).abs() > 0.05 {
                active = true;
            }
            self.pill_length_smoothed = next_pl;
        }

        let hidden_offset = if tight {
            0.0
        } else {
            (pill_cross + self.config.bottom_margin + 24.0) * self.hide_spring.value
        };
        let edge_margin = if tight {
            0.0
        } else {
            self.config.bottom_margin
        };

        let pill_main = if tight {
            (main_len_surface - self.pill_length_smoothed) * 0.5
        } else {
            match self.config.alignment {
                BarAlignment::Start => 12.0,
                BarAlignment::End => {
                    (main_len_surface - self.pill_length_smoothed - 12.0).max(0.0)
                }
                BarAlignment::Center => (main_len_surface - self.pill_length_smoothed) * 0.5,
            }
        };
        self.pill_rect = match pos {
            DockPosition::Bottom => {
                let bottom = self.surface_height - edge_margin + hidden_offset;
                [pill_main, bottom - pill_cross, self.pill_length_smoothed, pill_cross]
            }
            DockPosition::Top => {
                let top = edge_margin - hidden_offset;
                [pill_main, top, self.pill_length_smoothed, pill_cross]
            }
            DockPosition::Left => {
                let left = edge_margin - hidden_offset;
                [left, pill_main, pill_cross, self.pill_length_smoothed]
            }
            DockPosition::Right => {
                let right = self.surface_width - edge_margin + hidden_offset;
                [right - pill_cross, pill_main, pill_cross, self.pill_length_smoothed]
            }
        };

        let mut cursor_axis = pill_main + PILL_PAD_MAIN;
        let mut passed_open = false;
        let mut added_div = false;
        let mut new_hovered: Option<usize> = None;

        for (idx, item) in self.items.iter_mut().enumerate() {
            if !item.window_ids.is_empty() {
                passed_open = true;
            } else if passed_open && !added_div {
                added_div = true;
                cursor_axis += DIVIDER_GAP;
            }

            let w = icon_size * item.scale;
            item.center_axis = cursor_axis + w * 0.5;

            let mut bounce = 0.0;
            if let Some(start) = item.bounce_start {
                let elapsed = (now - start).as_secs_f32() * speed;
                if elapsed < BOUNCE_DURATION {
                    bounce = launch_bounce_offset(elapsed, BOUNCE_DURATION, if tight { 8.0 } else { 20.0 });
                    active = true;
                } else {
                    item.bounce_start = None;
                }
            }

            let grow = w - icon_size;
            let cross_base = (pill_cross - icon_size) * 0.5;
            match pos {
                DockPosition::Bottom => {
                    let base_y = self.pill_rect[1] + if tight { cross_base } else { PILL_PAD_CROSS };
                    item.draw_x = cursor_axis;
                    item.draw_y = (base_y - grow - bounce).max(2.0);
                }
                DockPosition::Top => {
                    let base_y = self.pill_rect[1] + if tight { cross_base } else { PILL_PAD_CROSS };
                    item.draw_x = cursor_axis;
                    item.draw_y = base_y + bounce;
                }
                DockPosition::Left => {
                    let base_x = self.pill_rect[0] + if tight { cross_base } else { PILL_PAD_CROSS };
                    item.draw_x = base_x + bounce;
                    item.draw_y = cursor_axis;
                }
                DockPosition::Right => {
                    let base_x = self.pill_rect[0] + if tight { cross_base } else { PILL_PAD_CROSS };
                    item.draw_x = (base_x - grow - bounce).max(2.0);
                    item.draw_y = cursor_axis;
                }
            }

            if in_mag_zone
                && self.context_menu.is_none()
                && pointer_main >= cursor_axis - spacing * 0.4
                && pointer_main <= cursor_axis + w + spacing * 0.4
            {
                new_hovered = Some(idx);
            }

            cursor_axis += w + spacing;
        }

        self.hovered_index = new_hovered;
        self.applet_rects.clear();
        self.hovered_applet = None;
        if !self.config.applets.is_empty() {
            if !self.items.is_empty() {
                cursor_axis += DIVIDER_GAP;
            }
            let ap_spacing = self.config.icon_spacing * 0.75;
            let cross_h = (icon_size * 0.82).max(28.0);
            for (i, &kind) in self.config.applets.iter().enumerate() {
                let len = self.applet_axis_len(kind, vertical);
                let rect = if vertical {
                    let rx = self.pill_rect[0] + (self.pill_rect[2] - icon_size * 0.88) * 0.5;
                    [rx, cursor_axis, icon_size * 0.88, len]
                } else {
                    let ry = self.pill_rect[1] + (self.pill_rect[3] - cross_h) * 0.5;
                    [cursor_axis, ry, len, cross_h]
                };
                if self.pointer_inside
                    && self.context_menu.is_none()
                    && self.pointer_x >= rect[0]
                    && self.pointer_x <= rect[0] + rect[2]
                    && self.pointer_y >= rect[1]
                    && self.pointer_y <= rect[1] + rect[3]
                {
                    self.hovered_applet = Some(kind);
                }
                self.applet_rects.push((kind, rect));
                cursor_axis += len;
                if i + 1 < self.config.applets.len() {
                    cursor_axis += ap_spacing;
                }
            }
        }
        self.update_window_switcher();
        let target_tt_alpha = if self.hovered_index.is_some()
            && self.context_menu.is_none()
            && self.window_switcher.is_none()
            && !tight
        {
            1.0
        } else {
            0.0
        };
        let next_tt_alpha = damp(self.tooltip_alpha, target_tt_alpha, 16.0 * speed, dt);
        if (next_tt_alpha - self.tooltip_alpha).abs() > 0.001 {
            active = true;
        }
        self.tooltip_alpha = next_tt_alpha;

        if let Some(idx) = self.hovered_index {
            let target_axis = self.items[idx].center_axis;
            if self.tooltip_axis < 1.0 {
                self.tooltip_axis = target_axis;
            } else {
                let na = damp(self.tooltip_axis, target_axis, 22.0 * speed, dt);
                if (na - self.tooltip_axis).abs() > 0.05 {
                    active = true;
                }
                self.tooltip_axis = na;
            }
        }

        if let Some(menu) = &mut self.context_menu {
            if self.pointer_x >= menu.x
                && self.pointer_x <= menu.x + menu.width
                && self.pointer_y >= menu.y
                && self.pointer_y <= menu.y + menu.height
            {
                let rel_y = self.pointer_y - menu.y - 6.0;
                let idx = (rel_y / 28.0).floor() as isize;
                if idx >= 0 && (idx as usize) < menu.items.len() {
                    menu.hovered_idx = Some(idx as usize);
                } else {
                    menu.hovered_idx = None;
                }
            } else {
                menu.hovered_idx = None;
            }
        }

        self.animating = active;
        active
    }

    pub fn on_pointer_move(&mut self, x: f32, y: f32) {
        self.pointer_x = x;
        self.pointer_y = y;
        self.pointer_inside = true;

        if let Some(drag) = &mut self.drag_state {
            let vertical = self.config.position.is_vertical();
            let pointer_main = if vertical { y } else { x };
            if !drag.active && (pointer_main - drag.start_axis).abs() > 10.0 {
                drag.active = true;
            }
            if drag.active {
                let app_id = drag.app_id.clone();
                if let Some(cur_idx) = self
                    .items
                    .iter()
                    .position(|i| i.app_id.eq_ignore_ascii_case(&app_id))
                {
                    if cur_idx > 0
                        && pointer_main < self.items[cur_idx - 1].center_axis + self.config.icon_size * 0.15
                    {
                        self.move_item(&app_id, -1);
                    } else if cur_idx + 1 < self.items.len()
                        && pointer_main > self.items[cur_idx + 1].center_axis - self.config.icon_size * 0.15
                    {
                        self.move_item(&app_id, 1);
                    }
                }
            }
        }

        self.animating = true;
    }

    pub fn on_pointer_leave(&mut self) {
        self.pointer_inside = false;
        self.hovered_index = None;
        self.window_switcher = None;
        self.drag_state = None;
        self.animating = true;
    }

    pub fn on_left_press(&mut self) {
        if self.window_switcher.is_some()
            || self.context_menu.is_some()
            || self.hovered_applet.is_some()
            || !self.config.drag_reorder_enabled
        {
            self.on_left_click();
            return;
        }
        if let Some(idx) = self.hovered_index {
            let vertical = self.config.position.is_vertical();
            let pointer_main = if vertical { self.pointer_y } else { self.pointer_x };
            self.drag_state = Some(DragState {
                app_id: self.items[idx].app_id.clone(),
                start_axis: pointer_main,
                active: false,
            });
            self.animating = true;
        }
    }

    pub fn on_left_release(&mut self) {
        if let Some(drag) = self.drag_state.take() {
            if !drag.active {
                self.on_left_click();
            } else {
                self.animating = true;
            }
        }
    }

    pub fn on_left_click(&mut self) {
        if let Some(sw) = self.window_switcher.take() {
            if let Some(idx) = sw.hovered_close {
                if let Some(entry) = sw.entries.get(idx) {
                    niri::close_window(entry.window_id);
                }
                self.animating = true;
                return;
            }
            if let Some(idx) = sw.hovered_row {
                if let Some(entry) = sw.entries.get(idx) {
                    niri::focus_window(entry.window_id);
                }
                self.animating = true;
                return;
            }
        }

        if let Some(menu) = self.context_menu.take() {
            if let Some(idx) = menu.hovered_idx {
                if let Some((_, action)) = menu.items.get(idx) {
                    self.execute_menu_action(&menu.app_id, *action);
                    return;
                }
            }
            return;
        }

        if let Some(kind) = self.hovered_applet {
            self.activate_applet(kind);
            return;
        }

        let Some(idx) = self.hovered_index else {
            return;
        };
        let item = &mut self.items[idx];
        if item.window_ids.is_empty() {
            if self.config.bounce_enabled {
                item.bounce_start = Some(Instant::now());
            }
            let cmd = item.exec.clone();
            niri::spawn_command(cmd);
        } else if item.window_ids.len() == 1 {
            niri::focus_window(item.window_ids[0]);
        } else {
            let next_id = if item.is_focused {
                item.window_ids[1 % item.window_ids.len()]
            } else {
                item.window_ids[0]
            };
            niri::focus_window(next_id);
        }
        self.animating = true;
    }

    pub fn on_right_click(&mut self) {
        if self.config.theme.is_compositor_glass() {
            // In tight compositor-glass mode, toggle pin directly on right-click if hovered
            if let Some(idx) = self.hovered_index {
                let app_id = self.items[idx].app_id.clone();
                self.toggle_pin(&app_id);
            }
            return;
        }

        let Some(idx) = self.hovered_index else {
            self.context_menu = None;
            return;
        };
        let item = &self.items[idx];
        let mut entries = Vec::new();
        if item.window_ids.is_empty() {
            entries.push(("Launch".to_string(), MenuAction::LaunchOrNewWindow));
        } else {
            entries.push(("New Window".to_string(), MenuAction::LaunchOrNewWindow));
        }
        if item.pinned {
            entries.push(("Unpin from Dock".to_string(), MenuAction::TogglePin));
        } else {
            entries.push(("Pin to Dock".to_string(), MenuAction::TogglePin));
        }
        if self.items.len() > 1 {
            let vertical = self.config.position.is_vertical();
            if idx > 0 {
                entries.push((
                    if vertical { "Move Up" } else { "Move Left" }.to_string(),
                    MenuAction::MovePrev,
                ));
            }
            if idx + 1 < self.items.len() {
                entries.push((
                    if vertical { "Move Down" } else { "Move Right" }.to_string(),
                    MenuAction::MoveNext,
                ));
            }
        }
        if !item.window_ids.is_empty() {
            entries.push(("Close Window".to_string(), MenuAction::CloseWindow));
        }

        let width = 152.0;
        let height = entries.len() as f32 * 28.0 + 12.0;
        let (x, y) = match self.config.position {
            DockPosition::Bottom => (
                (item.center_axis - width * 0.5).clamp(8.0, self.surface_width - width - 8.0),
                (item.draw_y - height - 10.0).max(6.0),
            ),
            DockPosition::Top => (
                (item.center_axis - width * 0.5).clamp(8.0, self.surface_width - width - 8.0),
                (item.draw_y + self.config.icon_size * item.scale + 10.0)
                    .min(self.surface_height - height - 6.0),
            ),
            DockPosition::Left => (
                (item.draw_x + self.config.icon_size * item.scale + 10.0)
                    .min(self.surface_width - width - 6.0),
                (item.center_axis - height * 0.5).clamp(8.0, self.surface_height - height - 8.0),
            ),
            DockPosition::Right => (
                (item.draw_x - width - 10.0).max(6.0),
                (item.center_axis - height * 0.5).clamp(8.0, self.surface_height - height - 8.0),
            ),
        };

        self.context_menu = Some(ContextMenu {
            app_id: item.app_id.clone(),
            x,
            y,
            width,
            height,
            items: entries,
            hovered_idx: None,
        });
        self.animating = true;
    }

    fn execute_menu_action(&mut self, app_id: &str, action: MenuAction) {
        match action {
            MenuAction::LaunchOrNewWindow => {
                if let Some(item) = self
                    .items
                    .iter_mut()
                    .find(|i| i.app_id.eq_ignore_ascii_case(app_id))
                {
                    if self.config.bounce_enabled {
                        item.bounce_start = Some(Instant::now());
                    }
                    let cmd = item.exec.clone();
                    niri::spawn_command(cmd);
                }
            }
            MenuAction::TogglePin => self.toggle_pin(app_id),
            MenuAction::MovePrev => self.move_item(app_id, -1),
            MenuAction::MoveNext => self.move_item(app_id, 1),
            MenuAction::CloseWindow => {
                if let Some(item) = self
                    .items
                    .iter()
                    .find(|i| i.app_id.eq_ignore_ascii_case(app_id))
                {
                    if let Some(&win_id) = item.window_ids.first() {
                        niri::close_window(win_id);
                    }
                }
            }
        }
    }

    pub fn toggle_pin(&mut self, app_id: &str) {
        if let Some(pos) = self
            .config
            .pinned_apps
            .iter()
            .position(|p| p.eq_ignore_ascii_case(app_id))
        {
            self.config.pinned_apps.remove(pos);
        } else {
            self.config.pinned_apps.push(app_id.to_string());
        }
        let _ = self.config.save();
        self.rebuild_items();
        self.animating = true;
    }

    fn move_item(&mut self, app_id: &str, delta: isize) {
        let mut order: Vec<String> = self.items.iter().map(|i| i.app_id.clone()).collect();
        for p in &self.config.pinned_apps {
            if !order.iter().any(|o| o.eq_ignore_ascii_case(p)) {
                order.push(p.clone());
            }
        }
        if let Some(pos) = order.iter().position(|p| p.eq_ignore_ascii_case(app_id)) {
            let target =
                (pos as isize + delta).clamp(0, order.len().saturating_sub(1) as isize) as usize;
            if target != pos {
                order.swap(pos, target);
                self.config.pinned_apps = order.clone();
                let mut disk_cfg = Config::load();
                if disk_cfg.bars.is_empty() {
                    disk_cfg.pinned_apps = order;
                } else {
                    for bar in &mut disk_cfg.bars {
                        if bar.position == self.config.position
                            && bar.filter == self.config.bar_filter
                        {
                            bar.pinned_apps = order.clone();
                        }
                    }
                    if let Some(b0) = disk_cfg.bars.first() {
                        disk_cfg.pinned_apps = b0.pinned_apps.clone();
                    }
                }
                let _ = disk_cfg.save();
                self.rebuild_items();
                self.animating = true;
            }
        }
    }

    fn activate_applet(&mut self, kind: AppletKind) {
        match kind {
            AppletKind::Clock => {
                self.clock_24h = !self.clock_24h;
                self.last_applet_poll = Instant::now() - Duration::from_secs(10);
                self.poll_applet_stats();
                self.animating = true;
            }
            AppletKind::AppLauncher => {
                for bin in ["fuzzel", "wofi", "rofi", "tofi-drun", "anyrun", "sherlock", "vicinae"] {
                    let ok = std::process::Command::new("which")
                        .arg(bin)
                        .output()
                        .map(|o| o.status.success())
                        .unwrap_or(false);
                    if ok {
                        let cmd = match bin {
                            "wofi" => {
                                vec!["wofi".to_string(), "--show".to_string(), "drun".to_string()]
                            }
                            "rofi" => {
                                vec!["rofi".to_string(), "-show".to_string(), "drun".to_string()]
                            }
                            other => vec![other.to_string()],
                        };
                        niri::spawn_command(cmd);
                        break;
                    }
                }
            }
            AppletKind::SystemMonitor => {
                for (bin, args) in [
                    ("missioncenter", vec![]),
                    ("gnome-system-monitor", vec![]),
                    ("kitty", vec!["-e", "btop"]),
                    ("alacritty", vec!["-e", "btop"]),
                    ("foot", vec!["btop"]),
                ] {
                    let ok = std::process::Command::new("which")
                        .arg(bin)
                        .output()
                        .map(|o| o.status.success())
                        .unwrap_or(false);
                    if ok {
                        let mut cmd = vec![bin.to_string()];
                        cmd.extend(args.into_iter().map(|s| s.to_string()));
                        niri::spawn_command(cmd);
                        break;
                    }
                }
            }
        }
    }

    /// Returns the interactive input rectangle `(x, y, width, height)` for Wayland `wl_region`.
    pub fn input_rect(&self) -> (i32, i32, i32, i32) {
        if self.config.theme.is_compositor_glass() {
            return (0, 0, self.surface_width as i32, self.surface_height as i32);
        }

        if let Some(sw) = &self.window_switcher {
            let min_x = self.pill_rect[0].min(sw.x) - 12.0;
            let min_y = self.pill_rect[1].min(sw.y) - 12.0;
            let max_x = (self.pill_rect[0] + self.pill_rect[2]).max(sw.x + sw.width) + 12.0;
            let max_y = (self.pill_rect[1] + self.pill_rect[3]).max(sw.y + sw.height) + 12.0;
            return (
                min_x.max(0.0) as i32,
                min_y.max(0.0) as i32,
                (max_x - min_x).max(20.0) as i32,
                (max_y - min_y).max(20.0) as i32,
            );
        }

        if let Some(menu) = &self.context_menu {
            let min_x = self.pill_rect[0].min(menu.x) - 12.0;
            let min_y = self.pill_rect[1].min(menu.y) - 12.0;
            let max_x = (self.pill_rect[0] + self.pill_rect[2]).max(menu.x + menu.width) + 12.0;
            let max_y = (self.pill_rect[1] + self.pill_rect[3]).max(menu.y + menu.height) + 12.0;
            return (
                min_x.max(0.0) as i32,
                min_y.max(0.0) as i32,
                (max_x - min_x).max(20.0) as i32,
                (max_y - min_y).max(20.0) as i32,
            );
        }

        let strip = 8;
        if self.hide_spring.value > 0.85 {
            let len = (self.pill_rect[2].max(self.pill_rect[3]).max(self.pill_length_smoothed) + 40.0).max(240.0) as i32;
            return match self.config.position {
                DockPosition::Bottom => {
                    let max_x = (self.surface_width as i32 - len).max(0);
                    let x = match self.config.alignment {
                        BarAlignment::Start => 0,
                        BarAlignment::End => max_x,
                        BarAlignment::Center => (self.pill_rect[0] as i32 - 20).clamp(0, max_x),
                    };
                    (x, (self.surface_height as i32 - strip).max(0), len, strip)
                }
                DockPosition::Top => {
                    let max_x = (self.surface_width as i32 - len).max(0);
                    let x = match self.config.alignment {
                        BarAlignment::Start => 0,
                        BarAlignment::End => max_x,
                        BarAlignment::Center => (self.pill_rect[0] as i32 - 20).clamp(0, max_x),
                    };
                    (x, 0, len, strip)
                }
                DockPosition::Left => {
                    let max_y = (self.surface_height as i32 - len).max(0);
                    let y = match self.config.alignment {
                        BarAlignment::Start => 0,
                        BarAlignment::End => max_y,
                        BarAlignment::Center => (self.pill_rect[1] as i32 - 20).clamp(0, max_y),
                    };
                    (0, y, strip, len)
                }
                DockPosition::Right => {
                    let max_y = (self.surface_height as i32 - len).max(0);
                    let y = match self.config.alignment {
                        BarAlignment::Start => 0,
                        BarAlignment::End => max_y,
                        BarAlignment::Center => (self.pill_rect[1] as i32 - 20).clamp(0, max_y),
                    };
                    ((self.surface_width as i32 - strip).max(0), y, strip, len)
                }
            };
        }

        let extra = if self.pointer_inside {
            self.config.icon_size * (self.config.magnification_scale - 1.0) + 28.0
        } else {
            10.0
        };
        match self.config.position {
            DockPosition::Bottom => {
                let x = (self.pill_rect[0] - 12.0).max(0.0) as i32;
                let y = ((self.pill_rect[1] - extra).max(0.0) as i32)
                    .min((self.surface_height as i32 - strip).max(0));
                let w = (self.pill_rect[2] + 24.0).max(40.0) as i32;
                let h = (self.surface_height as i32 - y).max(strip);
                (x, y, w, h)
            }
            DockPosition::Top => {
                let x = (self.pill_rect[0] - 12.0).max(0.0) as i32;
                let w = (self.pill_rect[2] + 24.0).max(40.0) as i32;
                let h = ((self.pill_rect[1] + self.pill_rect[3] + extra) as i32).max(strip);
                (x, 0, w, h)
            }
            DockPosition::Left => {
                let y = (self.pill_rect[1] - 12.0).max(0.0) as i32;
                let h = (self.pill_rect[3] + 24.0).max(40.0) as i32;
                let w = ((self.pill_rect[0] + self.pill_rect[2] + extra) as i32).max(strip);
                (0, y, w, h)
            }
            DockPosition::Right => {
                let x = ((self.pill_rect[0] - extra).max(0.0) as i32)
                    .min((self.surface_width as i32 - strip).max(0));
                let y = (self.pill_rect[1] - 12.0).max(0.0) as i32;
                let w = (self.surface_width as i32 - x).max(strip);
                let h = (self.pill_rect[3] + 24.0).max(40.0) as i32;
                (x, y, w, h)
            }
        }
    }

    pub unsafe fn render(&mut self, renderer: &mut Renderer) {
        let vp = (self.surface_width, self.surface_height);
        renderer.begin_frame(vp.0 as i32, vp.1 as i32);

        if self.hide_spring.value > 0.995 && !self.config.theme.is_compositor_glass() {
            return;
        }

        let mut colors = self.config.theme.colors();
        let pos = self.config.position;
        let vertical = pos.is_vertical();
        let tight = self.config.theme.is_compositor_glass();

        if self.config.theme == ThemePreset::Transparent && !self.config.transparent_border {
            colors.border_top[3] = 0.0;
            colors.border_bottom[3] = 0.0;
        }

        let mut glass_params = self.config.liquid_glass;
        if self.config.custom_bg_enabled {
            if let Some(bg) = parse_hex_color(&self.config.custom_bg_color) {
                let alpha = if self.config.custom_bg_semi_transparent {
                    self.config.custom_bg_opacity.clamp(0.05, 0.95)
                } else {
                    0.96
                };
                let tinted = [bg[0], bg[1], bg[2], alpha];
                colors.bg = tinted;
                colors.bg_top = if self.config.custom_bg_semi_transparent {
                    [
                        (bg[0] + 0.08).min(1.0),
                        (bg[1] + 0.08).min(1.0),
                        (bg[2] + 0.08).min(1.0),
                        (alpha + 0.06).min(0.96),
                    ]
                } else {
                    tinted
                };
                if !self.config.custom_bg_semi_transparent {
                    colors.is_glass = 0.0;
                    colors.inner_glow = [0.0, 0.0, 0.0, 0.0];
                } else if self.config.theme == ThemePreset::LiquidGlass {
                    // Drive Liquid Glass tint strength from color thickness slider
                    glass_params.tint = (alpha / 0.72).clamp(0.05, 1.0);
                }
                let lum = 0.299 * bg[0] + 0.587 * bg[1] + 0.114 * bg[2];
                if lum > 0.60 && (!self.config.custom_bg_semi_transparent || alpha > 0.45) {
                    colors.border_top = [0.0, 0.0, 0.0, 0.14];
                    colors.border_bottom = [0.0, 0.0, 0.0, 0.14];
                    colors.divider = [0.08, 0.09, 0.12, 0.22];
                    colors.dot_inactive = [0.10, 0.11, 0.14, 0.45];
                    colors.dot_active = [0.06, 0.07, 0.10, 0.94];
                } else {
                    colors.border_top = [1.0, 1.0, 1.0, 0.24];
                    colors.border_bottom = [1.0, 1.0, 1.0, 0.12];
                    colors.divider = [1.0, 1.0, 1.0, 0.24];
                    colors.dot_inactive = [1.0, 1.0, 1.0, 0.50];
                    colors.dot_active = [1.0, 1.0, 1.0, 0.96];
                }
            }
        }

        let draw_pill_shader = match self.config.theme {
            _ if self.config.custom_bg_enabled => true,
            ThemePreset::Liquid => false,
            ThemePreset::Transparent => self.config.transparent_border,
            _ => true,
        };

        if draw_pill_shader {
            let pad = if tight { 0.0 } else { SHADOW_PAD };
            let pill = [
                self.pill_rect[0] - pad,
                self.pill_rect[1] - pad,
                self.pill_rect[2] + pad * 2.0,
                self.pill_rect[3] + pad * 2.0,
            ];
            let cross = if vertical {
                self.pill_rect[2]
            } else {
                self.pill_rect[3]
            };
            let max_r = (cross * 0.48).min(36.0);
            let min_r = 10.0_f32.min(max_r);
            let radius = if self.config.theme == ThemePreset::LiquidGlass {
                min_r + (max_r - min_r) * self.config.liquid_glass.roundness.clamp(0.0, 1.0)
            } else {
                max_r
            };
            let pointer = if self.pointer_inside {
                Some((self.pointer_x, self.pointer_y))
            } else {
                None
            };
            renderer.draw_glass_pill(
                vp,
                pill,
                radius,
                pad,
                &colors,
                &glass_params,
                vertical,
                pointer,
            );
        }

        let icon_size = self.config.icon_size;
        let mut saw_open = false;
        let mut drew_divider = false;

        for item in &self.items {
            if !item.window_ids.is_empty() {
                saw_open = true;
            } else if saw_open && !drew_divider {
                drew_divider = true;
                let w = icon_size * item.scale;
                if vertical {
                    let div_y = item.center_axis - w * 0.5 - DIVIDER_GAP * 0.65;
                    let div_x = self.pill_rect[0] + 12.0;
                    let div_w = (self.pill_rect[2] - 24.0).max(12.0);
                    renderer.draw_solid_round_rect(vp, [div_x, div_y, div_w, 1.5], 0.75, colors.divider);
                } else {
                    let div_x = item.center_axis - w * 0.5 - DIVIDER_GAP * 0.65;
                    let div_y = self.pill_rect[1] + 12.0;
                    let div_h = (self.pill_rect[3] - 24.0).max(12.0);
                    renderer.draw_solid_round_rect(vp, [div_x, div_y, 1.5, div_h], 0.75, colors.divider);
                }
            }

            let w = icon_size * item.scale;
            if let Some(img) = self.loaded_icons.get(&item.icon_key) {
                let tex = renderer.ensure_icon_texture(&item.icon_key, img);
                match self.config.glass_icon_mode {
                    GlassIconMode::Off => renderer.draw_texture(
                        vp,
                        [item.draw_x, item.draw_y, w, w],
                        tex,
                        [1.0, 1.0, 1.0, 1.0],
                    ),
                    GlassIconMode::Normal => renderer.draw_glass_icon(
                        vp,
                        [item.draw_x, item.draw_y, w, w],
                        tex,
                        [1.0, 1.0, 1.0, 1.0],
                        false,
                    ),
                    GlassIconMode::Inverse => renderer.draw_glass_icon(
                        vp,
                        [item.draw_x, item.draw_y, w, w],
                        tex,
                        [1.0, 1.0, 1.0, 1.0],
                        true,
                    ),
                }
            }

            if !item.window_ids.is_empty() {
                let dot_col = if item.is_focused {
                    colors.dot_active
                } else {
                    colors.dot_inactive
                };
                let (dot_w, dot_h) = if vertical {
                    (4.0, if item.is_focused { 8.0 } else { 4.5 })
                } else {
                    (if item.is_focused { 8.0 } else { 4.5 }, 4.0)
                };
                let (dot_x, dot_y) = match pos {
                    DockPosition::Bottom => (
                        item.center_axis - dot_w * 0.5,
                        self.pill_rect[1] + self.pill_rect[3] - 6.0,
                    ),
                    DockPosition::Top => (item.center_axis - dot_w * 0.5, self.pill_rect[1] + 2.0),
                    DockPosition::Left => (self.pill_rect[0] + 2.0, item.center_axis - dot_h * 0.5),
                    DockPosition::Right => (
                        self.pill_rect[0] + self.pill_rect[2] - 6.0,
                        item.center_axis - dot_h * 0.5,
                    ),
                };
                renderer.draw_solid_round_rect(vp, [dot_x, dot_y, dot_w, dot_h], 2.0, dot_col);
            }

            if self.config.window_grouping == WindowGroupingMode::Badge && item.window_ids.len() >= 2
            {
                let count_str = item.window_ids.len().to_string();
                let badge_col = parse_hex_color(&self.config.badge_color)
                    .unwrap_or([0.94, 0.27, 0.27, 1.0]);
                let lum = 0.299 * badge_col[0] + 0.587 * badge_col[1] + 0.114 * badge_col[2];
                let text_col = if lum > 0.62 {
                    [0.08, 0.09, 0.12, 1.0]
                } else {
                    [1.0, 1.0, 1.0, 1.0]
                };
                let badge_h = 16.0;
                let badge_w = if count_str.len() > 1 { 21.0 } else { 16.0 };
                let bx = (item.draw_x + w - badge_w * 0.72).min(self.surface_width - badge_w - 2.0);
                let by = (item.draw_y - 2.0).max(1.0);
                renderer.draw_solid_round_rect(vp, [bx, by, badge_w, badge_h], badge_h * 0.5, badge_col);
                renderer.draw_text(
                    vp,
                    &count_str,
                    bx + badge_w * 0.5,
                    by + badge_h * 0.5,
                    11.0,
                    text_col,
                    false,
                );
            }
        }

        // Render dock applets (App Launcher, Clock, System Monitor)
        if !self.applet_rects.is_empty() {
            if let Some(&(_, first_rect)) = self.applet_rects.first() {
                if !self.items.is_empty() {
                    if vertical {
                        let div_x = self.pill_rect[0] + 12.0;
                        let div_y = first_rect[1] - DIVIDER_GAP * 0.55;
                        let div_w = (self.pill_rect[2] - 24.0).max(12.0);
                        renderer.draw_solid_round_rect(vp, [div_x, div_y, div_w, 1.5], 0.75, colors.divider);
                    } else {
                        let div_x = first_rect[0] - DIVIDER_GAP * 0.55;
                        let div_y = self.pill_rect[1] + 12.0;
                        let div_h = (self.pill_rect[3] - 24.0).max(12.0);
                        renderer.draw_solid_round_rect(vp, [div_x, div_y, 1.5, div_h], 0.75, colors.divider);
                    }
                }
            }

            let text_col = [1.0, 1.0, 1.0, 0.94];
            for &(kind, rect) in &self.applet_rects {
                let hovered = self.hovered_applet == Some(kind);
                let bg_col = if hovered {
                    [1.0, 1.0, 1.0, 0.22]
                } else {
                    [1.0, 1.0, 1.0, 0.10]
                };
                renderer.draw_solid_round_rect(vp, rect, 10.0, bg_col);
                let cx = rect[0] + rect[2] * 0.5;
                let cy = rect[1] + rect[3] * 0.5;
                match kind {
                    AppletKind::AppLauncher => {
                        let cell = (rect[2].min(rect[3]) * 0.20).clamp(4.0, 7.0);
                        let gap = cell * 0.55;
                        let start_x = cx - cell - gap * 0.5;
                        let start_y = cy - cell - gap * 0.5;
                        for gx in 0..2 {
                            for gy in 0..2 {
                                renderer.draw_solid_round_rect(
                                    vp,
                                    [
                                        start_x + gx as f32 * (cell + gap),
                                        start_y + gy as f32 * (cell + gap),
                                        cell,
                                        cell,
                                    ],
                                    cell * 0.3,
                                    text_col,
                                );
                            }
                        }
                    }
                    AppletKind::Clock => {
                        renderer.draw_text(
                            vp,
                            &self.cached_clock,
                            cx,
                            cy,
                            if vertical { 11.0 } else { 13.0 },
                            text_col,
                            false,
                        );
                    }
                    AppletKind::SystemMonitor => {
                        let label = if vertical {
                            format!("{}%", self.cached_cpu_pct)
                        } else {
                            format!("CPU {}%  RAM {}%", self.cached_cpu_pct, self.cached_ram_pct)
                        };
                        renderer.draw_text(
                            vp,
                            &label,
                            cx,
                            cy,
                            if vertical { 10.5 } else { 11.5 },
                            text_col,
                            false,
                        );
                    }
                }
            }
        }

        // Floating glass tooltip pill above/beside hovered icon
        if self.tooltip_alpha > 0.02 {
            if let Some(idx) = self.hovered_index {
                let item = &self.items[idx];
                let (tw, th) = renderer.measure_text(&item.display_name, 13.0);
                let box_w = tw + 24.0;
                let box_h = th + 12.0;
                let (box_x, box_y) = match pos {
                    DockPosition::Bottom => (
                        (self.tooltip_axis - box_w * 0.5)
                            .clamp(8.0, self.surface_width - box_w - 8.0),
                        (item.draw_y - box_h - 10.0).max(4.0),
                    ),
                    DockPosition::Top => (
                        (self.tooltip_axis - box_w * 0.5)
                            .clamp(8.0, self.surface_width - box_w - 8.0),
                        (item.draw_y + icon_size * item.scale + 10.0)
                            .min(self.surface_height - box_h - 4.0),
                    ),
                    DockPosition::Left => (
                        (item.draw_x + icon_size * item.scale + 10.0)
                            .min(self.surface_width - box_w - 4.0),
                        (self.tooltip_axis - box_h * 0.5)
                            .clamp(8.0, self.surface_height - box_h - 8.0),
                    ),
                    DockPosition::Right => (
                        (item.draw_x - box_w - 10.0).max(4.0),
                        (self.tooltip_axis - box_h * 0.5)
                            .clamp(8.0, self.surface_height - box_h - 8.0),
                    ),
                };

                let mut tt_colors = colors;
                tt_colors.bg = [
                    colors.tooltip_bg[0],
                    colors.tooltip_bg[1],
                    colors.tooltip_bg[2],
                    colors.tooltip_bg[3] * self.tooltip_alpha,
                ];
                tt_colors.bg_top = tt_colors.bg;
                tt_colors.border_top = [
                    colors.tooltip_border[0],
                    colors.tooltip_border[1],
                    colors.tooltip_border[2],
                    colors.tooltip_border[3] * self.tooltip_alpha,
                ];
                tt_colors.border_bottom = tt_colors.border_top;
                tt_colors.shadow_alpha *= self.tooltip_alpha * 0.7;

                let default_glass = LiquidGlassParams::default();
                renderer.draw_glass_pill(
                    vp,
                    [box_x - 8.0, box_y - 8.0, box_w + 16.0, box_h + 16.0],
                    box_h * 0.5,
                    8.0,
                    &tt_colors,
                    &default_glass,
                    false,
                    None,
                );
                let mut text_col = colors.tooltip_text;
                text_col[3] *= self.tooltip_alpha;
                renderer.draw_text(
                    vp,
                    &item.display_name,
                    box_x + box_w * 0.5,
                    box_y + box_h * 0.5,
                    13.0,
                    text_col,
                    false,
                );
            }
        }

        // Hover multi-window switcher popover
        if let Some(sw) = &self.window_switcher {
            let mut sw_colors = colors;
            sw_colors.bg = colors.menu_bg;
            sw_colors.bg_top = colors.menu_bg;
            let default_glass = LiquidGlassParams::default();
            renderer.draw_glass_pill(
                vp,
                [sw.x - 10.0, sw.y - 10.0, sw.width + 20.0, sw.height + 20.0],
                12.0,
                10.0,
                &sw_colors,
                &default_glass,
                false,
                None,
            );
            for (i, entry) in sw.entries.iter().enumerate() {
                let row_y = sw.y + 6.0 + i as f32 * 30.0;
                if sw.hovered_row == Some(i) {
                    renderer.draw_solid_round_rect(
                        vp,
                        [sw.x + 6.0, row_y, sw.width - 12.0, 28.0],
                        7.0,
                        colors.menu_hover,
                    );
                }
                if entry.is_focused {
                    renderer.draw_solid_round_rect(
                        vp,
                        [sw.x + 12.0, row_y + 11.0, 5.0, 5.0],
                        2.5,
                        colors.dot_active,
                    );
                }
                renderer.draw_text(
                    vp,
                    &entry.title,
                    sw.x + 22.0,
                    row_y + 14.0,
                    12.5,
                    colors.tooltip_text,
                    true,
                );
                let close_x = sw.x + sw.width - 26.0;
                let close_y = row_y + 4.0;
                if sw.hovered_close == Some(i) {
                    renderer.draw_solid_round_rect(
                        vp,
                        [close_x, close_y, 20.0, 20.0],
                        5.0,
                        [0.90, 0.25, 0.25, 0.85],
                    );
                }
                renderer.draw_text(
                    vp,
                    "x",
                    close_x + 10.0,
                    close_y + 10.0,
                    12.0,
                    colors.tooltip_text,
                    false,
                );
            }
        }

        // Right-click context menu

        if let Some(menu) = &self.context_menu {
            let mut menu_colors = colors;
            menu_colors.bg = colors.menu_bg;
            menu_colors.bg_top = colors.menu_bg;
            let default_glass = LiquidGlassParams::default();
            renderer.draw_glass_pill(
                vp,
                [menu.x - 10.0, menu.y - 10.0, menu.width + 20.0, menu.height + 20.0],
                12.0,
                10.0,
                &menu_colors,
                &default_glass,
                false,
                None,
            );
            for (i, (label, _)) in menu.items.iter().enumerate() {
                let row_y = menu.y + 6.0 + i as f32 * 28.0;
                if menu.hovered_idx == Some(i) {
                    renderer.draw_solid_round_rect(
                        vp,
                        [menu.x + 6.0, row_y, menu.width - 12.0, 26.0],
                        7.0,
                        colors.menu_hover,
                    );
                }
                renderer.draw_text(
                    vp,
                    label,
                    menu.x + 14.0,
                    row_y + 13.0,
                    13.0,
                    colors.tooltip_text,
                    true,
                );
            }
        }
    }

    fn update_window_switcher(&mut self) {
        if self.context_menu.is_some() || self.config.theme.is_compositor_glass() {
            self.window_switcher = None;
            return;
        }

        // Keep switcher open if pointer is inside it or crossing the 8px bridge gap
        if let Some(sw) = &mut self.window_switcher {
            let in_bridge = self.pointer_inside
                && self.pointer_x >= sw.x - 10.0
                && self.pointer_x <= sw.x + sw.width + 10.0
                && self.pointer_y >= sw.y - 10.0
                && self.pointer_y <= sw.y + sw.height + 10.0;
            if in_bridge {
                if self.pointer_x >= sw.x
                    && self.pointer_x <= sw.x + sw.width
                    && self.pointer_y >= sw.y
                    && self.pointer_y <= sw.y + sw.height
                {
                    let rel_y = self.pointer_y - sw.y - 6.0;
                    let idx = (rel_y / 30.0).floor() as isize;
                    if idx >= 0 && (idx as usize) < sw.entries.len() {
                        let row = idx as usize;
                        sw.hovered_row = Some(row);
                        let close_x = sw.x + sw.width - 28.0;
                        sw.hovered_close = if self.pointer_x >= close_x {
                            Some(row)
                        } else {
                            None
                        };
                    } else {
                        sw.hovered_row = None;
                        sw.hovered_close = None;
                    }
                } else {
                    sw.hovered_row = None;
                    sw.hovered_close = None;
                }
                return;
            }
        }

        let Some(idx) = self.hovered_index else {
            self.window_switcher = None;
            return;
        };
        let item = &self.items[idx];
        if item.window_ids.len() < 2 {
            self.window_switcher = None;
            return;
        }

        let entries: Vec<SwitcherEntry> = item
            .window_ids
            .iter()
            .filter_map(|&wid| {
                let w = self.windows.iter().find(|w| w.id == wid)?;
                let title = w
                    .title
                    .as_deref()
                    .filter(|t| !t.trim().is_empty())
                    .unwrap_or(&item.display_name);
                Some(SwitcherEntry {
                    window_id: wid,
                    title: truncate_label(title, 24),
                    is_focused: w.is_focused,
                })
            })
            .collect();

        if entries.len() < 2 {
            self.window_switcher = None;
            return;
        }

        let width = 232.0;
        let height = entries.len() as f32 * 30.0 + 12.0;
        let icon_s = self.config.icon_size * item.scale;
        let gap = 8.0;
        let (x, y) = match self.config.position {
            DockPosition::Bottom => (
                (item.center_axis - width * 0.5).clamp(8.0, self.surface_width - width - 8.0),
                (item.draw_y.min(self.pill_rect[1]) - height - gap).max(4.0),
            ),
            DockPosition::Top => (
                (item.center_axis - width * 0.5).clamp(8.0, self.surface_width - width - 8.0),
                ((item.draw_y + icon_s).max(self.pill_rect[1] + self.pill_rect[3]) + gap)
                    .min(self.surface_height - height - 4.0),
            ),
            DockPosition::Left => (
                ((item.draw_x + icon_s).max(self.pill_rect[0] + self.pill_rect[2]) + gap)
                    .min(self.surface_width - width - 4.0),
                (item.center_axis - height * 0.5).clamp(8.0, self.surface_height - height - 8.0),
            ),
            DockPosition::Right => (
                (item.draw_x.min(self.pill_rect[0]) - width - gap).max(4.0),
                (item.center_axis - height * 0.5).clamp(8.0, self.surface_height - height - 8.0),
            ),
        };

        self.window_switcher = Some(WindowSwitcher {
            app_id: item.app_id.clone(),
            x,
            y,
            width,
            height,
            entries,
            hovered_row: None,
            hovered_close: None,
        });
    }
}

fn truncate_label(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{collected}...")
    } else {
        collected
    }
}
