use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum GlassIconMode {
    #[default]
    Off,
    Normal,
    Inverse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DockPosition {
    Bottom,
    Top,
    Left,
    Right,
}

impl DockPosition {
    pub fn as_str(&self) -> &'static str {
        match self {
            DockPosition::Bottom => "bottom",
            DockPosition::Top => "top",
            DockPosition::Left => "left",
            DockPosition::Right => "right",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "bottom" | "b" => Some(DockPosition::Bottom),
            "top" | "t" => Some(DockPosition::Top),
            "left" | "l" => Some(DockPosition::Left),
            "right" | "r" => Some(DockPosition::Right),
            _ => None,
        }
    }

    pub fn is_vertical(self) -> bool {
        matches!(self, DockPosition::Left | DockPosition::Right)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AppletKind {
    AppLauncher,
    SystemMonitor,
    Clock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum BarAlignment {
    #[default]
    Center,
    Start,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemePreset {
    Liquid,
    #[serde(alias = "liquid-light", alias = "liquid-dark")]
    LiquidGlass,
    Blur,
    Transparent,
    TotalDark,
    TotalLight,
}

impl ThemePreset {
    pub fn as_str(&self) -> &'static str {
        match self {
            ThemePreset::Liquid => "liquid",
            ThemePreset::LiquidGlass => "liquid-glass",
            ThemePreset::Blur => "blur",
            ThemePreset::Transparent => "transparent",
            ThemePreset::TotalDark => "total-dark",
            ThemePreset::TotalLight => "total-light",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "liquid" | "clear" => Some(ThemePreset::Liquid),
            "liquid-glass" | "liquid_glass" | "liquid glass" | "lg" | "liquid-light"
            | "liquid_light" | "liquid light" | "ll" | "liquid-dark" | "liquid_dark"
            | "liquid dark" | "ld" => Some(ThemePreset::LiquidGlass),
            "blur" | "blure" | "frosted" => Some(ThemePreset::Blur),
            "transparent" | "transprent" => Some(ThemePreset::Transparent),
            "total-dark" | "total_dark" | "total dark" | "dark" | "td" => {
                Some(ThemePreset::TotalDark)
            }
            "total-light" | "total_light" | "total light" | "light" | "tl" => {
                Some(ThemePreset::TotalLight)
            }
            _ => None,
        }
    }

    pub fn is_compositor_glass(self) -> bool {
        matches!(self, ThemePreset::Liquid)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WindowGroupingMode {
    Badge,
    Separate,
}

impl WindowGroupingMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            WindowGroupingMode::Badge => "badge",
            WindowGroupingMode::Separate => "separate",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "badge" | "dot" | "group" | "grouped" => Some(WindowGroupingMode::Badge),
            "separate" | "split" | "windows" | "per-window" => Some(WindowGroupingMode::Separate),
            _ => None,
        }
    }
}

pub fn parse_hex_color(s: &str) -> Option<[f32; 4]> {
    let hex = s.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some([r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum VisibilityMode {
    SmartHide,
    AutoHide,
    AlwaysShow,
}

impl VisibilityMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            VisibilityMode::SmartHide => "smart-hide",
            VisibilityMode::AutoHide => "auto-hide",
            VisibilityMode::AlwaysShow => "always-show",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "smart" | "smart-hide" | "smarthide" => Some(VisibilityMode::SmartHide),
            "auto" | "autohide" | "auto-hide" => Some(VisibilityMode::AutoHide),
            "always" | "always-show" | "show" | "off" => Some(VisibilityMode::AlwaysShow),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BarFilter {
    All,
    PinnedOnly,
    OpenOnly,
    WorkspaceFocused,
}

impl BarFilter {
    pub fn as_str(&self) -> &'static str {
        match self {
            BarFilter::All => "all",
            BarFilter::PinnedOnly => "pinned-only",
            BarFilter::OpenOnly => "open-only",
            BarFilter::WorkspaceFocused => "workspace-focused",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "all" => Some(BarFilter::All),
            "pinned" | "pinned-only" => Some(BarFilter::PinnedOnly),
            "open" | "open-only" | "temp" | "temp-only" => Some(BarFilter::OpenOnly),
            "workspace" | "workspace-focused" | "active" => Some(BarFilter::WorkspaceFocused),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct LiquidGlassParams {
    /// Edge lens bend / refraction strength (0.0 ..= 1.0)
    pub refraction: f32,
    /// Chromatic RGB prism dispersion at the curved edge (0.0 ..= 1.0)
    pub dispersion: f32,
    /// Center frosted diffusion softness (0.0 ..= 1.0)
    pub frost: f32,
    /// Neutral glass tint opacity (0.0 ..= 1.0)
    pub tint: f32,
    /// Specular rim & 3D bevel highlight intensity (0.0 ..= 1.0)
    pub rim: f32,
    /// Corner roundness (0.0 = rounded rectangle, 1.0 = full capsule pill)
    pub roundness: f32,
}

impl Default for LiquidGlassParams {
    fn default() -> Self {
        Self {
            refraction: 0.65,
            dispersion: 0.45,
            frost: 0.25,
            tint: 0.28,
            rim: 0.85,
            roundness: 0.95,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BarConfig {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub filter: BarFilter,
    pub theme: ThemePreset,
    pub position: DockPosition,
    pub alignment: BarAlignment,
    pub visibility: VisibilityMode,
    pub window_grouping: WindowGroupingMode,
    pub badge_color: String,
    pub transparent_border: bool,
    pub custom_bg_enabled: bool,
    pub custom_bg_color: String,
    pub custom_bg_semi_transparent: bool,
    pub custom_bg_opacity: f32,
    pub icon_size: f32,
    pub magnification_enabled: bool,
    pub magnification_scale: f32,
    pub magnification_radius: f32,
    pub bounce_enabled: bool,
    pub drag_reorder_enabled: bool,
    pub animation_speed: f32,
    pub bottom_margin: f32,
    pub icon_spacing: f32,
    pub liquid_glass: LiquidGlassParams,
    pub glass_icon_mode: GlassIconMode,
    pub applets: Vec<AppletKind>,
    pub pinned_apps: Vec<String>,
}

impl Default for BarConfig {
    fn default() -> Self {
        Self {
            id: "bar-1".to_string(),
            name: "Main Bar".to_string(),
            enabled: true,
            filter: BarFilter::All,
            theme: ThemePreset::Liquid,
            position: DockPosition::Bottom,
            alignment: BarAlignment::Center,
            visibility: VisibilityMode::AlwaysShow,
            window_grouping: WindowGroupingMode::Badge,
            badge_color: "#ef4444".to_string(),
            transparent_border: false,
            custom_bg_enabled: false,
            custom_bg_color: "#18181b".to_string(),
            custom_bg_semi_transparent: false,
            custom_bg_opacity: 0.45,
            icon_size: 48.0,
            magnification_enabled: true,
            magnification_scale: 1.55,
            magnification_radius: 88.0,
            bounce_enabled: true,
            drag_reorder_enabled: true,
            animation_speed: 1.0,
            bottom_margin: 10.0,
            icon_spacing: 10.0,
            liquid_glass: LiquidGlassParams::default(),
            glass_icon_mode: GlassIconMode::Off,
            applets: Vec::new(),
            pinned_apps: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct LowRamOptions {
    pub animations: bool,
    pub tooltips: bool,
    pub applets: bool,
    pub high_res_icons: bool,
    pub gpu_glass: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub theme: ThemePreset,
    pub position: DockPosition,
    pub alignment: BarAlignment,
    pub visibility: VisibilityMode,
    pub window_grouping: WindowGroupingMode,
    pub badge_color: String,
    pub transparent_border: bool,
    pub custom_bg_enabled: bool,
    pub custom_bg_color: String,
    pub custom_bg_semi_transparent: bool,
    pub custom_bg_opacity: f32,
    pub bar_filter: BarFilter,
    pub icon_size: f32,
    pub magnification_enabled: bool,
    pub magnification_scale: f32,
    pub magnification_radius: f32,
    pub bounce_enabled: bool,
    pub drag_reorder_enabled: bool,
    pub animation_speed: f32,
    pub bottom_margin: f32,
    pub icon_spacing: f32,
    pub liquid_glass: LiquidGlassParams,
    pub glass_icon_mode: GlassIconMode,
    pub applets: Vec<AppletKind>,
    pub pinned_apps: Vec<String>,
    pub bars: Vec<BarConfig>,
    pub low_ram_mode: bool,
    pub low_ram_options: LowRamOptions,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: ThemePreset::Liquid,
            position: DockPosition::Bottom,
            alignment: BarAlignment::Center,
            visibility: VisibilityMode::AlwaysShow,
            window_grouping: WindowGroupingMode::Badge,
            badge_color: "#ef4444".to_string(),
            transparent_border: false,
            custom_bg_enabled: false,
            custom_bg_color: "#18181b".to_string(),
            custom_bg_semi_transparent: false,
            custom_bg_opacity: 0.45,
            bar_filter: BarFilter::All,
            icon_size: 48.0,
            magnification_enabled: true,
            magnification_scale: 1.55,
            magnification_radius: 88.0,
            bounce_enabled: true,
            drag_reorder_enabled: true,
            animation_speed: 1.0,
            bottom_margin: 10.0,
            icon_spacing: 10.0,
            liquid_glass: LiquidGlassParams::default(),
            glass_icon_mode: GlassIconMode::Off,
            applets: Vec::new(),
            pinned_apps: Vec::new(),
            bars: Vec::new(),
            low_ram_mode: false,
            low_ram_options: LowRamOptions::default(),
        }
    }
}

impl Config {
    pub fn primary_as_bar(&self) -> BarConfig {
        BarConfig {
            id: "bar-1".to_string(),
            name: "Bar 1".to_string(),
            enabled: true,
            filter: self.bar_filter,
            theme: self.theme,
            position: self.position,
            alignment: self.alignment,
            visibility: self.visibility,
            window_grouping: self.window_grouping,
            badge_color: self.badge_color.clone(),
            transparent_border: self.transparent_border,
            custom_bg_enabled: self.custom_bg_enabled,
            custom_bg_color: self.custom_bg_color.clone(),
            custom_bg_semi_transparent: self.custom_bg_semi_transparent,
            custom_bg_opacity: self.custom_bg_opacity,
            icon_size: self.icon_size,
            magnification_enabled: self.magnification_enabled,
            magnification_scale: self.magnification_scale,
            magnification_radius: self.magnification_radius,
            bounce_enabled: self.bounce_enabled,
            drag_reorder_enabled: self.drag_reorder_enabled,
            animation_speed: self.animation_speed,
            bottom_margin: self.bottom_margin,
            icon_spacing: self.icon_spacing,
            liquid_glass: self.liquid_glass,
            glass_icon_mode: self.glass_icon_mode,
            applets: self.applets.clone(),
            pinned_apps: self.pinned_apps.clone(),
        }
    }

    pub fn effective_bars(&self) -> Vec<Config> {
        if self.bars.is_empty() {
            return vec![self.clone()];
        }
        let mut out = Vec::new();
        for bar in &self.bars {
            if !bar.enabled {
                continue;
            }
            out.push(Config {
                theme: bar.theme,
                position: bar.position,
                alignment: bar.alignment,
                visibility: bar.visibility,
                window_grouping: bar.window_grouping,
                badge_color: bar.badge_color.clone(),
                transparent_border: bar.transparent_border,
                custom_bg_enabled: bar.custom_bg_enabled,
                custom_bg_color: bar.custom_bg_color.clone(),
                custom_bg_semi_transparent: bar.custom_bg_semi_transparent,
                custom_bg_opacity: bar.custom_bg_opacity,
                bar_filter: bar.filter,
                icon_size: bar.icon_size,
                magnification_enabled: bar.magnification_enabled,
                magnification_scale: bar.magnification_scale,
                magnification_radius: bar.magnification_radius,
                bounce_enabled: bar.bounce_enabled,
                drag_reorder_enabled: bar.drag_reorder_enabled,
                animation_speed: bar.animation_speed,
                bottom_margin: bar.bottom_margin,
                icon_spacing: bar.icon_spacing,
                liquid_glass: bar.liquid_glass,
                glass_icon_mode: bar.glass_icon_mode,
                applets: bar.applets.clone(),
                pinned_apps: bar.pinned_apps.clone(),
                bars: Vec::new(),
                low_ram_mode: self.low_ram_mode,
                low_ram_options: self.low_ram_options,
            });
        }
        if out.is_empty() {
            out.push(self.clone());
        }
        out
    }

    pub fn uses_gpu(&self) -> bool {
        !self.low_ram_mode || self.low_ram_options.gpu_glass
    }

    pub fn tooltips_enabled(&self) -> bool {
        !self.low_ram_mode || self.low_ram_options.tooltips
    }

    pub fn icon_raster_size(&self) -> u32 {
        if self.low_ram_mode && !self.low_ram_options.high_res_icons {
            64
        } else {
            128
        }
    }

    pub fn runtime_effective_bars(&self) -> Vec<Config> {
        let mut bars = self.effective_bars();
        if !self.low_ram_mode {
            return bars;
        }
        for cfg in &mut bars {
            if !self.low_ram_options.gpu_glass {
                if matches!(
                    cfg.theme,
                    ThemePreset::Liquid | ThemePreset::LiquidGlass | ThemePreset::Blur
                ) {
                    cfg.theme = ThemePreset::TotalDark;
                }
                cfg.glass_icon_mode = GlassIconMode::Off;
            }
            if !self.low_ram_options.animations {
                cfg.magnification_enabled = false;
                cfg.bounce_enabled = false;
            }
            if !self.low_ram_options.applets {
                cfg.applets.clear();
            }
        }
        bars
    }

    pub fn config_dir() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("drizzle")
    }

    pub fn config_path() -> PathBuf {
        Self::config_dir().join("config.toml")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(contents) = fs::read_to_string(&path) {
            if let Ok(cfg) = toml::from_str::<Config>(&contents) {
                return cfg.sanitized();
            }
        }
        let cfg = Self::default();
        let _ = cfg.save();
        cfg
    }

    pub fn sanitized(mut self) -> Self {
        self.icon_size = self.icon_size.clamp(28.0, 96.0);
        self.magnification_scale = self.magnification_scale.clamp(1.0, 2.2);
        self.magnification_radius = self.magnification_radius.clamp(40.0, 220.0);
        self.animation_speed = self.animation_speed.clamp(0.25, 3.0);
        self.bottom_margin = self.bottom_margin.clamp(0.0, 48.0);
        self.icon_spacing = self.icon_spacing.clamp(4.0, 24.0);
        self
    }

    pub fn save(&self) -> Result<(), String> {
        let dir = Self::config_dir();
        fs::create_dir_all(&dir).map_err(|e| format!("failed to create config dir: {e}"))?;
        let data =
            toml::to_string_pretty(self).map_err(|e| format!("failed to serialize config: {e}"))?;
        fs::write(Self::config_path(), data).map_err(|e| format!("failed to write config: {e}"))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ThemeColors {
    pub bg: [f32; 4],
    pub bg_top: [f32; 4],
    pub border_top: [f32; 4],
    pub border_bottom: [f32; 4],
    pub inner_glow: [f32; 4],
    pub shadow_alpha: f32,
    pub divider: [f32; 4],
    pub dot_inactive: [f32; 4],
    pub dot_active: [f32; 4],
    pub tooltip_bg: [f32; 4],
    pub tooltip_border: [f32; 4],
    pub tooltip_text: [f32; 4],
    pub menu_bg: [f32; 4],
    pub menu_hover: [f32; 4],
    pub is_glass: f32,
}

impl ThemePreset {
    pub fn colors(self) -> ThemeColors {
        match self {
            ThemePreset::Liquid => ThemeColors {
                bg: [0.0, 0.0, 0.0, 0.0],
                bg_top: [0.0, 0.0, 0.0, 0.0],
                border_top: [0.0, 0.0, 0.0, 0.0],
                border_bottom: [0.0, 0.0, 0.0, 0.0],
                inner_glow: [0.0, 0.0, 0.0, 0.0],
                shadow_alpha: 0.0,
                divider: [1.0, 1.0, 1.0, 0.28],
                dot_inactive: [1.0, 1.0, 1.0, 0.58],
                dot_active: [1.0, 1.0, 1.0, 0.96],
                tooltip_bg: [0.10, 0.11, 0.15, 0.72],
                tooltip_border: [1.0, 1.0, 1.0, 0.22],
                tooltip_text: [0.98, 0.98, 1.0, 1.0],
                menu_bg: [0.10, 0.11, 0.15, 0.82],
                menu_hover: [1.0, 1.0, 1.0, 0.16],
                is_glass: 0.0,
            },
            ThemePreset::Transparent => ThemeColors {
                bg: [0.0, 0.0, 0.0, 0.0],
                bg_top: [0.0, 0.0, 0.0, 0.0],
                border_top: [1.0, 1.0, 1.0, 0.42],
                border_bottom: [1.0, 1.0, 1.0, 0.20],
                inner_glow: [0.0, 0.0, 0.0, 0.0],
                shadow_alpha: 0.0,
                divider: [1.0, 1.0, 1.0, 0.28],
                dot_inactive: [1.0, 1.0, 1.0, 0.58],
                dot_active: [1.0, 1.0, 1.0, 0.96],
                tooltip_bg: [0.10, 0.11, 0.15, 0.72],
                tooltip_border: [1.0, 1.0, 1.0, 0.22],
                tooltip_text: [0.98, 0.98, 1.0, 1.0],
                menu_bg: [0.10, 0.11, 0.15, 0.82],
                menu_hover: [1.0, 1.0, 1.0, 0.16],
                is_glass: 0.0,
            },
            ThemePreset::Blur => ThemeColors {
                bg: [0.06, 0.08, 0.10, 0.38],
                bg_top: [0.06, 0.08, 0.10, 0.38],
                border_top: [0.0, 0.0, 0.0, 0.0],
                border_bottom: [0.0, 0.0, 0.0, 0.0],
                inner_glow: [0.0, 0.0, 0.0, 0.0],
                shadow_alpha: 0.20,
                divider: [1.0, 1.0, 1.0, 0.24],
                dot_inactive: [1.0, 1.0, 1.0, 0.55],
                dot_active: [1.0, 1.0, 1.0, 0.96],
                tooltip_bg: [0.10, 0.12, 0.15, 0.84],
                tooltip_border: [0.0, 0.0, 0.0, 0.0],
                tooltip_text: [0.96, 0.97, 1.0, 1.0],
                menu_bg: [0.10, 0.12, 0.15, 0.90],
                menu_hover: [1.0, 1.0, 1.0, 0.16],
                is_glass: 2.0,
            },
            ThemePreset::LiquidGlass => ThemeColors {
                bg: [0.80, 0.85, 0.94, 0.22],
                bg_top: [0.96, 0.98, 1.0, 0.34],
                border_top: [1.0, 1.0, 1.0, 0.82],
                border_bottom: [0.86, 0.91, 0.98, 0.36],
                inner_glow: [1.0, 1.0, 1.0, 0.26],
                shadow_alpha: 0.34,
                divider: [1.0, 1.0, 1.0, 0.34],
                dot_inactive: [1.0, 1.0, 1.0, 0.56],
                dot_active: [1.0, 1.0, 1.0, 0.96],
                tooltip_bg: [0.12, 0.14, 0.18, 0.78],
                tooltip_border: [1.0, 1.0, 1.0, 0.32],
                tooltip_text: [0.98, 0.98, 1.0, 1.0],
                menu_bg: [0.12, 0.14, 0.18, 0.86],
                menu_hover: [1.0, 1.0, 1.0, 0.18],
                is_glass: 1.0,
            },
            ThemePreset::TotalDark => ThemeColors {
                bg: [0.06, 0.06, 0.08, 0.95],
                bg_top: [0.09, 0.09, 0.11, 0.96],
                border_top: [0.24, 0.24, 0.28, 0.90],
                border_bottom: [0.16, 0.16, 0.20, 0.90],
                inner_glow: [1.0, 1.0, 1.0, 0.03],
                shadow_alpha: 0.55,
                divider: [1.0, 1.0, 1.0, 0.18],
                dot_inactive: [1.0, 1.0, 1.0, 0.45],
                dot_active: [1.0, 1.0, 1.0, 0.96],
                tooltip_bg: [0.08, 0.08, 0.10, 0.96],
                tooltip_border: [0.26, 0.26, 0.30, 0.90],
                tooltip_text: [0.95, 0.95, 0.97, 1.0],
                menu_bg: [0.08, 0.08, 0.10, 0.97],
                menu_hover: [1.0, 1.0, 1.0, 0.12],
                is_glass: 0.0,
            },
            ThemePreset::TotalLight => ThemeColors {
                bg: [0.95, 0.95, 0.97, 0.95],
                bg_top: [0.98, 0.98, 0.99, 0.97],
                border_top: [1.0, 1.0, 1.0, 0.95],
                border_bottom: [0.80, 0.81, 0.85, 0.90],
                inner_glow: [1.0, 1.0, 1.0, 0.10],
                shadow_alpha: 0.24,
                divider: [0.10, 0.10, 0.14, 0.20],
                dot_inactive: [0.15, 0.15, 0.20, 0.45],
                dot_active: [0.08, 0.08, 0.12, 0.92],
                tooltip_bg: [0.97, 0.97, 0.99, 0.97],
                tooltip_border: [0.82, 0.83, 0.87, 0.95],
                tooltip_text: [0.08, 0.08, 0.10, 1.0],
                menu_bg: [0.97, 0.97, 0.99, 0.98],
                menu_hover: [0.0, 0.0, 0.0, 0.08],
                is_glass: 0.0,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn low_ram_mode_overrides_runtime_without_mutating_saved_config() {
        let mut cfg = Config::default();
        cfg.theme = ThemePreset::LiquidGlass;
        cfg.glass_icon_mode = GlassIconMode::Normal;
        cfg.magnification_enabled = true;
        cfg.bounce_enabled = true;
        cfg.applets = vec![AppletKind::Clock, AppletKind::SystemMonitor];

        // Normal mode: preserves everything
        assert!(cfg.uses_gpu());
        assert!(cfg.tooltips_enabled());
        assert_eq!(cfg.icon_raster_size(), 128);
        let normal = cfg.runtime_effective_bars();
        assert_eq!(normal[0].theme, ThemePreset::LiquidGlass);
        assert!(normal[0].magnification_enabled);
        assert_eq!(normal[0].applets.len(), 2);

        // Enable Low RAM Mode with all options off
        cfg.low_ram_mode = true;
        assert!(!cfg.uses_gpu());
        assert!(!cfg.tooltips_enabled());
        assert_eq!(cfg.icon_raster_size(), 64);
        let low = cfg.runtime_effective_bars();
        assert_eq!(low[0].theme, ThemePreset::TotalDark);
        assert_eq!(low[0].glass_icon_mode, GlassIconMode::Off);
        assert!(!low[0].magnification_enabled);
        assert!(!low[0].bounce_enabled);
        assert!(low[0].applets.is_empty());

        // Original config fields remain intact for restoration
        assert_eq!(cfg.theme, ThemePreset::LiquidGlass);
        assert!(cfg.magnification_enabled);
        assert_eq!(cfg.applets.len(), 2);

        // Selective checkboxes re-enable individual features
        cfg.low_ram_options.animations = true;
        cfg.low_ram_options.tooltips = true;
        cfg.low_ram_options.applets = true;
        cfg.low_ram_options.high_res_icons = true;
        cfg.low_ram_options.gpu_glass = true;
        assert!(cfg.uses_gpu());
        assert!(cfg.tooltips_enabled());
        assert_eq!(cfg.icon_raster_size(), 128);
        let custom = cfg.runtime_effective_bars();
        assert_eq!(custom[0].theme, ThemePreset::LiquidGlass);
        assert!(custom[0].magnification_enabled);
        assert_eq!(custom[0].applets.len(), 2);
    }
}
