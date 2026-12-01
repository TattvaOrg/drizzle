use crate::animation::{damp, gaussian_magnify, launch_bounce_offset, Spring};
use crate::config::{Config, VisibilityMode};
use crate::desktop::DesktopIndex;
use crate::icons::{IconImage, IconLoader};
use crate::niri::{self, NiriEvent, NiriWindow, NiriWorkspace};
use crate::renderer::Renderer;
use std::collections::HashMap;
use std::time::Instant;

const PILL_PAD_X: f32 = 14.0;
const PILL_PAD_Y: f32 = 9.0;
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
    pub center_x: f32,
    pub draw_y: f32,
    pub bounce_start: Option<Instant>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    LaunchOrNewWindow,
    TogglePin,
    CloseWindow,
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
    pub pill_width_smoothed: f32,
    pub hide_spring: Spring,
    pub tooltip_alpha: f32,
    pub tooltip_x: f32,
    pub context_menu: Option<ContextMenu>,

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
            surface_width: 960.0,
            surface_height: 180.0,
            pointer_x: -1000.0,
            pointer_y: -1000.0,
            pointer_inside: false,
            hovered_index: None,
            pill_rect: [0.0; 4],
            pill_width_smoothed: 0.0,
            hide_spring: Spring::new(0.0),
            tooltip_alpha: 0.0,
            tooltip_x: 0.0,
            context_menu: None,
            last_tick: Instant::now(),
            animating: true,
        };
        state.rebuild_items();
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
        let mut sorted_windows: Vec<&NiriWindow> = self.windows.iter().collect();
        sorted_windows.sort_by_key(|w| {
            let ws_idx = w
                .workspace_id
                .and_then(|id| ws_idx_map.get(&id).copied())
                .unwrap_or(u8::MAX);
            let pos = w.layout.pos_in_scrolling_layout.unwrap_or([usize::MAX, usize::MAX]);
            (ws_idx, pos[0], pos[1], w.id)
        });

        let mut grouped: HashMap<String, Vec<(u64, bool)>> = HashMap::new();
        let mut order_running: Vec<String> = Vec::new();
        for w in sorted_windows {
            let Some(app_id) = w.app_id.as_ref().filter(|s| !s.is_empty()) else {
                continue;
            };
            let key = app_id.to_ascii_lowercase();
            if !grouped.contains_key(&key) {
                order_running.push(app_id.clone());
            }
            grouped.entry(key).or_default().push((w.id, w.is_focused));
        }

        let pinned_apps = self.config.pinned_apps.clone();
        let mut new_items = Vec::new();
        let mut seen_keys = Vec::new();

        // 1. Opened windows/apps first, ordered left-to-right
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

        // 2. Pinned apps that are not currently open
        for pinned_id in &pinned_apps {
            let key = pinned_id.to_ascii_lowercase();
            if seen_keys.contains(&key) {
                continue;
            }
            seen_keys.push(key.clone());
            let item = self.make_item(
                pinned_id,
                true,
                &[],
                prev_scales.get(&key).copied().unwrap_or(1.0),
                prev_bounces.get(&key).copied().flatten(),
            );
            new_items.push(item);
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
        let icon_key = format!("{}::{}", app_id.to_ascii_lowercase(), icon_name.as_deref().unwrap_or(""));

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
            center_x: 0.0,
            draw_y: 0.0,
            bounce_start,
        }
    }

    pub fn should_hide(&self) -> bool {
        if self.pointer_inside || self.context_menu.is_some() {
            return false;
        }
        match self.config.visibility {
            VisibilityMode::AlwaysShow => false,
            VisibilityMode::AutoHide => true,
            VisibilityMode::SmartHide => {
                // Hide when the active workspace has at least one window.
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

    pub fn tick(&mut self) -> bool {
        let now = Instant::now();
        let dt = (now - self.last_tick).as_secs_f32().clamp(0.001, 0.05);
        self.last_tick = now;

        let speed = self.config.animation_speed;
        let hide_target = if self.should_hide() { 1.0 } else { 0.0 };
        let mut active = self.hide_spring.step(hide_target, 16.0 * speed, dt);

        let icon_size = self.config.icon_size;
        let spacing = self.config.icon_spacing;
        let pill_height = icon_size + PILL_PAD_Y * 2.0;
        let hidden_offset = pill_height + self.config.bottom_margin + 24.0;
        let y_offset = self.hide_spring.value * hidden_offset;

        let base_pill_bottom = self.surface_height - self.config.bottom_margin + y_offset;
        let base_icon_y = base_pill_bottom - PILL_PAD_Y - icon_size;

        // Determine hover magnification zone
        let in_mag_zone = self.pointer_inside
            && self.hide_spring.value < 0.35
            && self.pointer_y >= (base_pill_bottom - pill_height - icon_size * 0.9);

        let mut total_width = PILL_PAD_X * 2.0;
        let mut has_divider = false;
        let mut saw_open = false;

        // First pass: update each icon's scale and compute total width
        let item_count = self.items.len();
        let mut approx_x = self.surface_width * 0.5 - self.pill_width_smoothed * 0.5 + PILL_PAD_X;
        for (idx, item) in self.items.iter_mut().enumerate() {
            if !item.window_ids.is_empty() {
                saw_open = true;
            } else if saw_open && !has_divider {
                has_divider = true;
                approx_x += DIVIDER_GAP;
                total_width += DIVIDER_GAP;
            }

            let target_scale = if in_mag_zone && self.config.magnification_enabled {
                let item_cx = if item.center_x > 1.0 {
                    item.center_x
                } else {
                    approx_x + icon_size * 0.5
                };
                gaussian_magnify(
                    (self.pointer_x - item_cx).abs(),
                    self.config.magnification_scale,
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
            total_width += w;
            if idx + 1 < item_count {
                total_width += spacing;
            }
            approx_x += w + spacing;
        }

        if self.items.is_empty() {
            total_width = 80.0;
        }

        if self.pill_width_smoothed < 1.0 {
            self.pill_width_smoothed = total_width;
        } else {
            let next_pw = damp(self.pill_width_smoothed, total_width, 20.0 * speed, dt);
            if (next_pw - self.pill_width_smoothed).abs() > 0.05 {
                active = true;
            }
            self.pill_width_smoothed = next_pw;
        }

        let pill_x = (self.surface_width - self.pill_width_smoothed) * 0.5;
        let pill_y = base_pill_bottom - pill_height;
        self.pill_rect = [pill_x, pill_y, self.pill_width_smoothed, pill_height];

        // Second pass: place icons accurately inside the pill
        let mut cursor_x = pill_x + PILL_PAD_X;
        let mut passed_open = false;
        let mut added_div = false;
        let mut new_hovered: Option<usize> = None;

        for (idx, item) in self.items.iter_mut().enumerate() {
            if !item.window_ids.is_empty() {
                passed_open = true;
            } else if passed_open && !added_div {
                added_div = true;
                cursor_x += DIVIDER_GAP;
            }

            let w = icon_size * item.scale;
            let cx = cursor_x + w * 0.5;
            item.center_x = cx;

            let mut bounce_y = 0.0;
            if let Some(start) = item.bounce_start {
                let elapsed = (now - start).as_secs_f32() * speed;
                if elapsed < BOUNCE_DURATION {
                    bounce_y = launch_bounce_offset(elapsed, BOUNCE_DURATION, 20.0);
                    active = true;
                } else {
                    item.bounce_start = None;
                }
            }

            // Grow upward from the dock baseline like macOS
            item.draw_y = base_icon_y - (w - icon_size) - bounce_y;

            if in_mag_zone
                && self.context_menu.is_none()
                && self.pointer_x >= cursor_x - spacing * 0.4
                && self.pointer_x <= cursor_x + w + spacing * 0.4
                && self.pointer_y >= item.draw_y - 8.0
                && self.pointer_y <= base_pill_bottom
            {
                new_hovered = Some(idx);
            }

            cursor_x += w + spacing;
        }

        self.hovered_index = new_hovered;
        let target_tt_alpha = if self.hovered_index.is_some() && self.context_menu.is_none() {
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
            let target_x = self.items[idx].center_x;
            if self.tooltip_x < 1.0 {
                self.tooltip_x = target_x;
            } else {
                let nx = damp(self.tooltip_x, target_x, 22.0 * speed, dt);
                if (nx - self.tooltip_x).abs() > 0.05 {
                    active = true;
                }
                self.tooltip_x = nx;
            }
        }

        // Update context menu hover
        if let Some(menu) = &mut self.context_menu {
            if self.pointer_x >= menu.x
                && self.pointer_x <= menu.x + menu.width
                && self.pointer_y >= menu.y
                && self.pointer_y <= menu.y + menu.height
            {
                let rel_y = self.pointer_y - menu.y - 6.0;
                let row_h = 28.0;
                let idx = (rel_y / row_h).floor() as isize;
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
        self.animating = true;
    }

    pub fn on_pointer_leave(&mut self) {
        self.pointer_inside = false;
        self.hovered_index = None;
        self.animating = true;
    }

    pub fn on_left_click(&mut self) {
        if let Some(menu) = self.context_menu.take() {
            if let Some(idx) = menu.hovered_idx {
                if let Some((_, action)) = menu.items.get(idx) {
                    self.execute_menu_action(&menu.app_id, *action);
                    return;
                }
            }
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
            // Cycle through windows of this app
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
        if !item.window_ids.is_empty() {
            entries.push(("Close Window".to_string(), MenuAction::CloseWindow));
        }

        let width = 152.0;
        let height = entries.len() as f32 * 28.0 + 12.0;
        let x = (item.center_x - width * 0.5).clamp(8.0, self.surface_width - width - 8.0);
        let y = (item.draw_y - height - 10.0).max(6.0);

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
            MenuAction::TogglePin => {
                self.toggle_pin(app_id);
            }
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

    /// Returns the interactive input rectangle `(x, y, width, height)` for Wayland `wl_region`.
    pub fn input_rect(&self) -> (i32, i32, i32, i32) {
        if let Some(menu) = &self.context_menu {
            let min_x = self.pill_rect[0].min(menu.x) - 12.0;
            let max_x = (self.pill_rect[0] + self.pill_rect[2]).max(menu.x + menu.width) + 12.0;
            let min_y = menu.y - 6.0;
            let h = self.surface_height - min_y;
            return (
                min_x.max(0.0) as i32,
                min_y.max(0.0) as i32,
                (max_x - min_x).max(20.0) as i32,
                h.max(20.0) as i32,
            );
        }

        if self.hide_spring.value > 0.85 {
            // Thin bottom-edge hover trigger strip when hidden
            let strip_w = (self.pill_width_smoothed + 40.0).max(240.0) as i32;
            let strip_x = ((self.surface_width as i32 - strip_w) / 2).max(0);
            let strip_h = 4;
            let strip_y = (self.surface_height as i32 - strip_h).max(0);
            return (strip_x, strip_y, strip_w, strip_h);
        }

        let extra_top = if self.pointer_inside {
            self.config.icon_size * (self.config.magnification_scale - 1.0) + 28.0
        } else {
            10.0
        };
        let x = (self.pill_rect[0] - 12.0).max(0.0) as i32;
        let y = (self.pill_rect[1] - extra_top).max(0.0) as i32;
        let w = (self.pill_rect[2] + 24.0).max(40.0) as i32;
        let h = (self.surface_height as i32 - y).max(20);
        (x, y, w, h)
    }

    pub unsafe fn render(&mut self, renderer: &mut Renderer) {
        let vp = (self.surface_width, self.surface_height);
        renderer.begin_frame(vp.0 as i32, vp.1 as i32);

        if self.hide_spring.value > 0.995 {
            return;
        }

        let colors = self.config.theme.colors();
        let pill = [
            self.pill_rect[0] - SHADOW_PAD,
            self.pill_rect[1] - SHADOW_PAD,
            self.pill_rect[2] + SHADOW_PAD * 2.0,
            self.pill_rect[3] + SHADOW_PAD * 2.0,
        ];
        let radius = (self.pill_rect[3] * 0.34).min(24.0);
        renderer.draw_glass_pill(vp, pill, radius, SHADOW_PAD, &colors);

        let icon_size = self.config.icon_size;
        let mut saw_open = false;
        let mut drew_divider = false;

        for item in &self.items {
            if !item.window_ids.is_empty() {
                saw_open = true;
            } else if saw_open && !drew_divider {
                drew_divider = true;
                let w = icon_size * item.scale;
                let div_x = item.center_x - w * 0.5 - DIVIDER_GAP * 0.65;
                let div_y = self.pill_rect[1] + 12.0;
                let div_h = (self.pill_rect[3] - 24.0).max(12.0);
                renderer.draw_solid_round_rect(vp, [div_x, div_y, 1.5, div_h], 0.75, colors.divider);
            }

            let w = icon_size * item.scale;
            let x = item.center_x - w * 0.5;
            if let Some(img) = self.loaded_icons.get(&item.icon_key) {
                let tex = renderer.ensure_icon_texture(&item.icon_key, img);
                renderer.draw_texture(vp, [x, item.draw_y, w, w], tex, [1.0, 1.0, 1.0, 1.0]);
            }

            if !item.window_ids.is_empty() {
                let dot_col = if item.is_focused {
                    colors.dot_active
                } else {
                    colors.dot_inactive
                };
                let dot_w = if item.is_focused { 8.0 } else { 4.5 };
                let dot_h = 4.0;
                let dot_x = item.center_x - dot_w * 0.5;
                let dot_y = self.pill_rect[1] + self.pill_rect[3] - 6.0;
                renderer.draw_solid_round_rect(vp, [dot_x, dot_y, dot_w, dot_h], 2.0, dot_col);
            }
        }

        // Floating glass tooltip pill above hovered icon
        if self.tooltip_alpha > 0.02 {
            if let Some(idx) = self.hovered_index {
                let item = &self.items[idx];
                let (tw, th) = renderer.measure_text(&item.display_name, 13.0);
                let pad_x = 12.0;
                let pad_y = 6.0;
                let box_w = tw + pad_x * 2.0;
                let box_h = th + pad_y * 2.0;
                let box_x = (self.tooltip_x - box_w * 0.5)
                    .clamp(8.0, self.surface_width - box_w - 8.0);
                let box_y = (item.draw_y - box_h - 10.0).max(4.0);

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

                renderer.draw_glass_pill(
                    vp,
                    [box_x - 8.0, box_y - 8.0, box_w + 16.0, box_h + 16.0],
                    box_h * 0.5,
                    8.0,
                    &tt_colors,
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

        // Right-click context menu
        if let Some(menu) = &self.context_menu {
            let mut menu_colors = colors;
            menu_colors.bg = colors.menu_bg;
            menu_colors.bg_top = colors.menu_bg;
            renderer.draw_glass_pill(
                vp,
                [menu.x - 10.0, menu.y - 10.0, menu.width + 20.0, menu.height + 20.0],
                12.0,
                10.0,
                &menu_colors,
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
}
