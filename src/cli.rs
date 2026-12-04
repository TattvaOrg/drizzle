use crate::config::{
    parse_hex_color, BarFilter, Config, DockPosition, ThemePreset, VisibilityMode,
    WindowGroupingMode,
};
use crate::ipc::{self, IpcCommand};
use crate::wayland;
use clap::{Args, Parser, Subcommand};
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};

#[derive(Parser, Debug)]
#[command(
    name = "drizzle",
    version,
    about = "Low-RAM macOS-style Liquid Glass dock for Wayland and niri"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Open the Drizzle Settings GUI window
    #[command(visible_alias = "settings")]
    Gui,

    /// Run the Wayland dock daemon in the foreground
    Daemon,

    /// Switch to pure transparent Liquid theme (or pass 'glass' for client-side Liquid Glass)
    Liquid {
        #[arg(value_name = "VARIANT", help = "optional: glass")]
        variant: Option<String>,
    },

    /// Switch to clean Blur theme
    #[command(visible_alias = "blure")]
    Blur,

    /// Switch to Total Dark theme
    Dark,

    /// Switch to Total Light theme
    Light,

    /// Switch to transparent theme (-n border for no border, -y border for border)
    #[command(visible_alias = "transprent")]
    Transparent(TransparentArgs),

    /// Set dock position (bottom, top, left, right)
    Pos {
        #[arg(value_name = "SIDE")]
        side: String,
    },

    /// Set theme by name (liquid, liquid-glass, blur, transparent, total-dark, total-light)
    Theme {
        #[arg(value_name = "NAME")]
        name: String,
    },

    /// Enable auto-hide mode
    Autohide,

    /// Enable smart auto-hide mode (hides when a window overlaps)
    SmartHide,

    /// Always show the dock
    AlwaysShow,

    /// Set multi-window grouping mode ('badge' or 'separate')
    Grouping {
        #[arg(value_name = "MODE")]
        mode: String,
    },

    /// Set top-right window count badge color (hex #rrggbb)
    BadgeColor {
        #[arg(value_name = "HEX")]
        color: String,
    },

    /// Set custom solid dock background color (hex #rrggbb or 'off')
    BgColor {
        #[arg(value_name = "HEX_OR_OFF")]
        color: String,
    },

    /// Set primary bar content filter ('all', 'pinned-only', 'open-only', 'workspace-focused')
    Filter {
        #[arg(value_name = "FILTER")]
        mode: String,
    },

    /// Set base icon size in pixels (28 - 96)
    Size {
        #[arg(value_name = "PIXELS")]
        px: f32,
    },

    /// Configure hover magnification (e.g. '1.6' or 'off')
    Magnify {
        #[arg(value_name = "SCALE_OR_OFF")]
        value: String,
    },

    /// Toggle launch bounce animation (on or off)
    Bounce {
        #[arg(value_name = "ON_OR_OFF")]
        state: String,
    },

    /// Toggle ultra-low RAM mode (on or off)
    LowRam {
        #[arg(value_name = "ON_OR_OFF")]
        state: String,
    },

    /// Set animation speed multiplier (0.25 - 3.0)
    Speed {
        #[arg(value_name = "MULTIPLIER")]
        factor: f32,
    },

    /// Pin an application ID to the dock
    Pin {
        #[arg(value_name = "APP_ID")]
        app_id: String,
    },

    /// Unpin an application ID from the dock
    Unpin {
        #[arg(value_name = "APP_ID")]
        app_id: String,
    },

    /// Start the dock (use -r to enable autostart on reboot)
    Start(RebootFlag),

    /// Stop the dock (use -r to disable autostart on reboot)
    Stop(RebootFlag),

    /// Restart the dock
    Restart,

    /// Show current dock status and configuration
    Status,

    /// Reload config.toml from disk
    Reload,

    /// Update drizzle from the git repository and reinstall
    Update,

    /// Uninstall drizzle binary, systemd unit, and optional config
    Uninstall,
}

#[derive(Args, Debug)]
pub struct RebootFlag {
    /// Also enable/disable systemd user autostart on reboot
    #[arg(short = 'r', long = "reboot")]
    pub reboot: bool,
}

#[derive(Args, Debug)]
pub struct TransparentArgs {
    /// Disable border (-n border)
    #[arg(short = 'n', conflicts_with = "yes")]
    pub no: bool,

    /// Enable border (-y border)
    #[arg(short = 'y', conflicts_with = "no")]
    pub yes: bool,

    /// Optional target keyword ('border')
    #[arg(value_name = "TARGET")]
    pub target: Option<String>,
}

pub fn run() -> Result<(), String> {
    let cli = Cli::parse();
    let Some(cmd) = cli.command else {
        // Default to showing help if invoked with no arguments
        use clap::CommandFactory;
        Cli::command().print_help().map_err(|e| e.to_string())?;
        println!();
        return Ok(());
    };

    match cmd {
        Commands::Gui => launch_gui(),

        Commands::Daemon => wayland::run_daemon(),

        Commands::Liquid { variant } => {
            let theme = match variant.as_deref().map(|s| s.trim().to_ascii_lowercase()).as_deref() {
                None => ThemePreset::Liquid,
                Some("glass" | "g" | "light" | "l" | "dark" | "d") => ThemePreset::LiquidGlass,
                Some(other) => {
                    return Err(format!(
                        "unknown liquid variant '{other}': omit for pure liquid, or use 'glass'"
                    ))
                }
            };
            apply_theme(theme)
        }

        Commands::Blur => apply_theme(ThemePreset::Blur),

        Commands::Dark => apply_theme(ThemePreset::TotalDark),
        Commands::Light => apply_theme(ThemePreset::TotalLight),

        Commands::Transparent(args) => {
            if let Some(t) = &args.target {
                if !t.eq_ignore_ascii_case("border") {
                    return Err(format!("unknown argument '{t}': expected 'border'"));
                }
            }
            let border = args.yes && !args.no;
            let mut cfg = Config::load();
            cfg.theme = ThemePreset::Transparent;
            cfg.transparent_border = border;
            cfg.save()?;
            send_or_note(
                IpcCommand::SetTransparent { border },
                if border {
                    "theme set to transparent (with border)"
                } else {
                    "theme set to transparent (no border)"
                },
            )
        }

        Commands::Pos { side } => {
            let pos = DockPosition::from_name(&side).ok_or_else(|| {
                format!("unknown position '{side}': expected bottom, top, left, or right")
            })?;
            apply_position(pos)
        }

        Commands::Theme { name } => {
            let theme = ThemePreset::from_name(&name).ok_or_else(|| {
                format!(
                    "unknown theme '{name}': expected liquid, liquid-glass, blur, transparent, total-dark, or total-light"
                )
            })?;
            apply_theme(theme)
        }

        Commands::Autohide => apply_visibility(VisibilityMode::AutoHide),
        Commands::SmartHide => apply_visibility(VisibilityMode::SmartHide),
        Commands::AlwaysShow => apply_visibility(VisibilityMode::AlwaysShow),

        Commands::Grouping { mode } => {
            let g = WindowGroupingMode::from_name(&mode).ok_or_else(|| {
                format!("unknown grouping mode '{mode}': expected 'badge' or 'separate'")
            })?;
            let mut cfg = Config::load();
            cfg.window_grouping = g;
            cfg.save()?;
            send_or_note(
                IpcCommand::SetGrouping { mode: g },
                &format!("window grouping set to {}", g.as_str()),
            )
        }

        Commands::BadgeColor { color } => {
            if parse_hex_color(&color).is_none() {
                return Err(format!("invalid hex color '{color}': expected '#rrggbb'"));
            }
            let normalized = if color.trim().starts_with('#') {
                color.trim().to_string()
            } else {
                format!("#{}", color.trim())
            };
            let mut cfg = Config::load();
            cfg.badge_color = normalized.clone();
            cfg.save()?;
            send_or_note(
                IpcCommand::SetBadgeColor {
                    color: normalized.clone(),
                },
                &format!("badge color set to {normalized}"),
            )
        }

        Commands::BgColor { color } => {
            let trimmed = color.trim();
            let mut cfg = Config::load();
            if trimmed.eq_ignore_ascii_case("off") {
                cfg.custom_bg_enabled = false;
                if let Some(b1) = cfg.bars.first_mut() {
                    b1.custom_bg_enabled = false;
                }
                cfg.save()?;
                return send_or_note(IpcCommand::Reload, "custom solid background disabled");
            }
            if parse_hex_color(trimmed).is_none() {
                return Err(format!(
                    "invalid hex color '{color}': expected '#rrggbb' or 'off'"
                ));
            }
            let normalized = if trimmed.starts_with('#') {
                trimmed.to_string()
            } else {
                format!("#{trimmed}")
            };
            cfg.custom_bg_enabled = true;
            cfg.custom_bg_color = normalized.clone();
            if let Some(b1) = cfg.bars.first_mut() {
                b1.custom_bg_enabled = true;
                b1.custom_bg_color = normalized.clone();
            }
            cfg.save()?;
            send_or_note(
                IpcCommand::Reload,
                &format!("custom solid background set to {normalized}"),
            )
        }

        Commands::Filter { mode } => {
            let f = BarFilter::from_name(&mode).ok_or_else(|| {
                format!(
                    "unknown filter '{mode}': expected all, pinned-only, open-only, or workspace-focused"
                )
            })?;
            let mut cfg = Config::load();
            cfg.bar_filter = f;
            if let Some(b1) = cfg.bars.first_mut() {
                b1.filter = f;
            }
            cfg.save()?;
            send_or_note(IpcCommand::Reload, &format!("bar filter set to {}", f.as_str()))
        }

        Commands::Size { px } => {
            let mut cfg = Config::load();
            cfg.icon_size = px.clamp(28.0, 96.0);
            cfg.save()?;
            send_or_note(IpcCommand::SetIconSize { size: cfg.icon_size }, "icon size updated")
        }

        Commands::Magnify { value } => {
            let v = value.trim().to_ascii_lowercase();
            let (enabled, scale) = if v == "off" || v == "false" || v == "0" {
                (false, None)
            } else if v == "on" || v == "true" {
                (true, None)
            } else {
                let s: f32 = v
                    .parse()
                    .map_err(|_| format!("invalid magnification value '{value}': use a number or 'off'"))?;
                (true, Some(s.clamp(1.0, 2.2)))
            };
            let mut cfg = Config::load();
            cfg.magnification_enabled = enabled;
            if let Some(s) = scale {
                cfg.magnification_scale = s;
            }
            cfg.save()?;
            send_or_note(
                IpcCommand::SetMagnification { enabled, scale },
                "magnification updated",
            )
        }

        Commands::Bounce { state } => {
            let enabled = parse_bool_flag(&state)?;
            let mut cfg = Config::load();
            cfg.bounce_enabled = enabled;
            cfg.save()?;
            send_or_note(IpcCommand::SetBounce { enabled }, "bounce updated")
        }

        Commands::LowRam { state } => {
            let enabled = parse_bool_flag(&state)?;
            let mut cfg = Config::load();
            cfg.low_ram_mode = enabled;
            cfg.save()?;
            let options = cfg.low_ram_options;
            send_or_note(
                IpcCommand::SetLowRam { enabled, options },
                if enabled {
                    "low RAM mode enabled"
                } else {
                    "low RAM mode disabled"
                },
            )
        }

        Commands::Speed { factor } => {
            let speed = factor.clamp(0.25, 3.0);
            let mut cfg = Config::load();
            cfg.animation_speed = speed;
            cfg.save()?;
            send_or_note(
                IpcCommand::SetAnimationSpeed { speed },
                "animation speed updated",
            )
        }

        Commands::Pin { app_id } => {
            let mut cfg = Config::load();
            if !cfg
                .pinned_apps
                .iter()
                .any(|p| p.eq_ignore_ascii_case(&app_id))
            {
                cfg.pinned_apps.push(app_id.clone());
                cfg.save()?;
            }
            send_or_note(IpcCommand::Pin { app_id }, "app pinned")
        }

        Commands::Unpin { app_id } => {
            let mut cfg = Config::load();
            cfg.pinned_apps
                .retain(|p| !p.eq_ignore_ascii_case(&app_id));
            cfg.save()?;
            send_or_note(IpcCommand::Unpin { app_id }, "app unpinned")
        }

        Commands::Start(flags) => start_service(flags.reboot),
        Commands::Stop(flags) => stop_service(flags.reboot),
        Commands::Restart => restart_service(),
        Commands::Status => show_status(),
        Commands::Reload => send_or_note(IpcCommand::Reload, "reloaded"),
        Commands::Update => update_drizzle(),
        Commands::Uninstall => uninstall_drizzle(),
    }
}

fn apply_theme(theme: ThemePreset) -> Result<(), String> {
    let mut cfg = Config::load();
    cfg.theme = theme;
    cfg.save()?;
    send_or_note(
        IpcCommand::SetTheme { theme },
        &format!("theme set to {}", theme.as_str()),
    )
}

fn apply_visibility(mode: VisibilityMode) -> Result<(), String> {
    let mut cfg = Config::load();
    cfg.visibility = mode;
    cfg.save()?;
    send_or_note(
        IpcCommand::SetVisibility { mode },
        &format!("visibility set to {}", mode.as_str()),
    )
}

fn apply_position(position: DockPosition) -> Result<(), String> {
    let mut cfg = Config::load();
    cfg.position = position;
    cfg.save()?;
    send_or_note(
        IpcCommand::SetPosition { position },
        &format!("position set to {}", position.as_str()),
    )
}

fn send_or_note(cmd: IpcCommand, fallback_msg: &str) -> Result<(), String> {
    match ipc::send_command(&cmd) {
        Ok(resp) => {
            if resp.ok {
                println!("{}", resp.message);
                Ok(())
            } else {
                Err(resp.message)
            }
        }
        Err(_) => {
            println!("{fallback_msg} (saved to config; daemon is not currently running)");
            Ok(())
        }
    }
}

fn parse_bool_flag(s: &str) -> Result<bool, String> {
    match s.trim().to_ascii_lowercase().as_str() {
        "on" | "true" | "1" | "yes" => Ok(true),
        "off" | "false" | "0" | "no" => Ok(false),
        other => Err(format!("invalid flag '{other}': expected 'on' or 'off'")),
    }
}

fn has_systemd_unit() -> bool {
    dirs::config_dir()
        .map(|d| d.join("systemd/user/drizzle.service").is_file())
        .unwrap_or(false)
}

fn disable_marker_path() -> PathBuf {
    Config::config_dir().join(".autostart_disabled")
}

pub fn is_autostart_disabled() -> bool {
    disable_marker_path().exists()
}

pub fn start_service_cmd(enable_reboot: bool) -> Result<String, String> {
    let marker = disable_marker_path();
    if marker.exists() && !enable_reboot {
        return Err(
            "drizzle autostart was disabled with 'drizzle stop -r'. Run 'drizzle start -r' to re-enable and start it."
                .to_string(),
        );
    }

    if enable_reboot {
        let _ = fs::remove_file(&marker);
        if has_systemd_unit() {
            let _ = Command::new("systemctl")
                .args(["--user", "reset-failed", "drizzle.service"])
                .status();
            let status = Command::new("systemctl")
                .args(["--user", "enable", "--now", "drizzle.service"])
                .status();
            if matches!(status, Ok(s) if s.success()) {
                return Ok("drizzle enabled on reboot and started".to_string());
            }
            return Err("failed to start drizzle.service (check 'journalctl --user -u drizzle.service -n 20')".to_string());
        }
    }

    if has_systemd_unit() {
        let _ = Command::new("systemctl")
            .args(["--user", "reset-failed", "drizzle.service"])
            .status();
        let status = Command::new("systemctl")
            .args(["--user", "start", "drizzle.service"])
            .status();
        if matches!(status, Ok(s) if s.success()) {
            return Ok("drizzle started".to_string());
        }
        return Err("failed to start drizzle.service (check 'journalctl --user -u drizzle.service -n 20')".to_string());
    }

    if ipc::send_command(&IpcCommand::Status).is_ok() {
        return Ok("drizzle is already running".to_string());
    }

    let exe = std::env::current_exe().map_err(|e| format!("failed to locate executable: {e}"))?;
    Command::new(exe)
        .arg("daemon")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("failed to launch drizzle daemon: {e}"))?;
    Ok("drizzle daemon started".to_string())
}

fn start_service(enable_reboot: bool) -> Result<(), String> {
    let msg = start_service_cmd(enable_reboot)?;
    println!("{msg}");
    Ok(())
}

pub fn stop_service_cmd(disable_reboot: bool) -> Result<String, String> {
    if disable_reboot {
        let dir = Config::config_dir();
        let _ = fs::create_dir_all(&dir);
        let _ = fs::write(disable_marker_path(), b"disabled\n");
        if has_systemd_unit() {
            let _ = Command::new("systemctl")
                .args(["--user", "disable", "--now", "drizzle.service"])
                .status();
        }
    } else if has_systemd_unit() {
        let _ = Command::new("systemctl")
            .args(["--user", "stop", "drizzle.service"])
            .status();
    }

    let _ = ipc::send_command(&IpcCommand::Quit);
    if disable_reboot {
        Ok("drizzle stopped and disabled on reboot (use 'drizzle start -r' to re-enable)".to_string())
    } else {
        Ok("drizzle stopped".to_string())
    }
}

fn stop_service(disable_reboot: bool) -> Result<(), String> {
    let msg = stop_service_cmd(disable_reboot)?;
    println!("{msg}");
    Ok(())
}

pub fn restart_service_cmd() -> Result<String, String> {
    if disable_marker_path().exists() {
        return Err(
            "drizzle autostart was disabled with 'drizzle stop -r'. Run 'drizzle start -r' to re-enable and start it."
                .to_string(),
        );
    }
    if has_systemd_unit() {
        let _ = Command::new("systemctl")
            .args(["--user", "reset-failed", "drizzle.service"])
            .status();
        let status = Command::new("systemctl")
            .args(["--user", "restart", "drizzle.service"])
            .status();
        if matches!(status, Ok(s) if s.success()) {
            return Ok("drizzle restarted".to_string());
        }
        return Err("failed to restart drizzle.service (check 'journalctl --user -u drizzle.service -n 20')".to_string());
    }
    let _ = ipc::send_command(&IpcCommand::Quit);
    std::thread::sleep(std::time::Duration::from_millis(250));
    start_service_cmd(false)
}

fn restart_service() -> Result<(), String> {
    let msg = restart_service_cmd()?;
    println!("{msg}");
    Ok(())
}

fn show_status() -> Result<(), String> {
    let cfg = Config::load();
    let running = ipc::send_command(&IpcCommand::Status).is_ok();
    let autostart_disabled = disable_marker_path().exists();

    println!("status: {}", if running { "running" } else { "stopped" });
    println!(
        "autostart: {}",
        if autostart_disabled {
            "disabled (use 'drizzle start -r')"
        } else {
            "enabled"
        }
    );
    println!("theme: {}", cfg.theme.as_str());
    println!("position: {}", cfg.position.as_str());
    println!("visibility: {}", cfg.visibility.as_str());
    println!("icon_size: {:.0}px", cfg.icon_size);
    println!(
        "magnification: {} ({:.2}x)",
        if cfg.magnification_enabled { "on" } else { "off" },
        cfg.magnification_scale
    );
    println!(
        "bounce: {}",
        if cfg.bounce_enabled { "on" } else { "off" }
    );
    println!("animation_speed: {:.2}x", cfg.animation_speed);
    println!("pinned_apps: {}", cfg.pinned_apps.join(", "));
    Ok(())
}

fn update_drizzle() -> Result<(), String> {
    let repo_dir = option_env!("CARGO_MANIFEST_DIR")
        .map(PathBuf::from)
        .filter(|p| p.join("Cargo.toml").is_file());

    if let Some(dir) = repo_dir {
        println!("Updating drizzle from {}...", dir.display());
        let pull = Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(["pull", "--ff-only"])
            .status()
            .map_err(|e| format!("git pull failed: {e}"))?;
        if !pull.success() {
            return Err("git pull failed".to_string());
        }
        let install = Command::new("bash")
            .arg(dir.join("install.sh"))
            .arg("--local")
            .status()
            .map_err(|e| format!("install.sh failed: {e}"))?;
        if !install.success() {
            return Err("install.sh failed".to_string());
        }
        println!("drizzle updated successfully");
        return Ok(());
    }

    Err("source repository not found; clone https://github.com/TattvaOrg/drizzle and run ./install.sh".to_string())
}

fn uninstall_drizzle() -> Result<(), String> {
    let _ = stop_service(true);

    if let Some(cfg_dir) = dirs::config_dir() {
        let unit = cfg_dir.join("systemd/user/drizzle.service");
        if unit.is_file() {
            let _ = fs::remove_file(&unit);
            let _ = Command::new("systemctl")
                .args(["--user", "daemon-reload"])
                .status();
            println!("removed {}", unit.display());
        }
    }

    if let Some(home) = dirs::home_dir() {
        for name in ["drizzle", "drizzle-gui"] {
            let bin = home.join(".local/bin").join(name);
            if bin.is_file() {
                let _ = fs::remove_file(&bin);
                println!("removed {}", bin.display());
            }
        }
    }

    let _ = fs::remove_file(ipc::socket_path());
    println!(
        "drizzle uninstalled (config preserved at {})",
        Config::config_path().display()
    );
    Ok(())
}

fn launch_gui() -> Result<(), String> {
    let exe = std::env::current_exe().ok();
    let sibling = exe
        .as_ref()
        .and_then(|p| p.parent())
        .map(|dir| dir.join("drizzle-gui"))
        .filter(|p| p.is_file());

    let program = sibling.unwrap_or_else(|| PathBuf::from("drizzle-gui"));
    let status = Command::new(&program)
        .status()
        .map_err(|e| format!("failed to launch {}: {e}", program.display()))?;
    if !status.success() {
        return Err(format!("drizzle-gui exited with {status}"));
    }
    Ok(())
}
