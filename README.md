<div align=center>

# drizzle

<img width="300"  alt="drizzle-liquid" src="https://github.com/user-attachments/assets/28d848e3-66fc-4f63-a4d7-c8667e0c1006" /> <br>
<img width="300"  alt="drizzle" src="https://github.com/user-attachments/assets/c96aa450-bd92-4361-b2d0-0c90fb7722a5" /> 
<img width="300" alt="drizzle-line" src="https://github.com/user-attachments/assets/3738197e-6067-476e-97b6-cc77b5938a50" /> <br>
<img width="300" alt="drizzle-forested" src="https://github.com/user-attachments/assets/d6922039-6b2c-41a0-86ff-3d4471575887" />
<img width="300"  alt="drizzle-dark" src="https://github.com/user-attachments/assets/884b38fc-866d-48b5-b352-b46da4098de4" />

</div>

> A lightweight, low-RAM, Liquid Glass dock for Wayland, built in Rust with native `niri` IPC and OpenGL ES shaders.

## Features

- **Ultra-Low Memory Footprint**: Built directly on `smithay-client-toolkit`, `wayland-egl`, and OpenGL ES 2.0 (`glow`), avoiding heavy GUI toolkits or JavaScript runtimes.
- **Seven Built-In Themes**:
  - `liquid` (Default: compositor-backed transparent dock for `lniri` `layer-rule` liquid-glass shaders)
  - `liquid-glass` (macOS-style adaptive refractive glass with specular meniscus and chromatic edge dispersion)
  - `blur` (Clean smooth blurred backdrop without edge lights)
  - `transparent` (`-n border` for pure transparent with no border, `-y border` for transparent with a 1px glass border)
  - `total-dark` (Solid deep obsidian matte dock)
  - `total-light` (Solid crisp alabaster light dock)
- **Four Screen Positions**: Anchor to `bottom`, `top`, `left`, or `right` with automatic horizontal/vertical layout, inward magnification, tooltips, and auto-hide slide direction.
- **macOS-Style Smooth Animations**:
  - Frame-rate-independent Gaussian hover magnification wave
  - Damped launch bounce animation
  - Critically damped spring slide for Smart Auto-Hide and Auto-Hide
  - Floating glass tooltip pill above hovered icons
  - Active and focused window indicator dots
  - Right-click context menu (Launch / New Window, Pin / Unpin, Close Window)
- **Native niri Integration**: Connects directly to `$NIRI_SOCKET` event stream for instant window tracking, focus switching, and smart overlap detection.
- **Full CLI & Settings GUI**:
  - Live-reloading `drizzle` CLI commands over a UNIX socket without restarting the dock.
  - Native GTK4 + libadwaita settings app (`drizzle gui` / `drizzle settings` or **Drizzle Settings** in your app launcher) with custom SVG icons and automatic Light/Dark mode.

<!-- 
```
 ┃   . Per-Theme Overhead
 ┃
 ┃    Theme                  │ Extra        │ CPU / Screencopy			 │ GPU Shader Work
 ┃                           │ Backdrop RAM │                                    │
 ┃    ───────────────────────┼──────────────┼────────────────────────────────────┼─────────────────────────────────────────────
 ┃    Liquid (Compositor)    │ 0 B          │ None (offloaded to lniri)          │ Pill shader skipped (draw_pill_shader =
 ┃                           │              │                                    │ false in src/dock.rs)
 ┃    Transparent            │ 0 B          │ None                               │ Skipped if transparent_border = false;
 ┃                           │              │                                    │ border-only SDF if true
 ┃    Solid (TotalDark,      │ 0 B          │ None                               │ Single-pass rounded-rect fill + shadow +
 ┃    TotalLight, custom_bg) │              │                                    │ border (is_glass = 0.0)
 ┃    Blur                   │ ~1 MB at 1×  │ zwlr_screencopy every 250ms (4 Hz) │ Single-pass 9-tap sample_backdrop_blur
 ┃                           │ scale*       │ when visible			 │(is_glass = 2.0)
 ┃    Liquid Glass           │ ~1 MB at 1×  │ zwlr_screencopy every 250ms (4 Hz) │ Single-pass RGB lens refraction + optional
 ┃                           │ scale* (+ 20 │ when visible			 │ 9-tap frost + specular rim (is_glass = 1.0)
 ┃                           │ B for 5 f32  │                                    │
 ┃                           │ uniforms)    │                                    │
 ┃
```
-->

## Installation

### Quick Install

```bash
curl -fsSL https://raw.githubusercontent.com/TattvaOrg/drizzle/main/install.sh -o install.sh
bash install.sh
```

The installer lets you choose between:

1. **Install latest release (recommended)**: Downloads the pre-compiled binary directly from the latest GitHub Release (no Rust toolchain required).
2. **Install from main branch directly (dev only)**: Downloads the latest automated `dev-main` CI build from `main` (or builds from `main` source if no CI build exists yet).

You can also pass flags non-interactively:

```bash
./install.sh --release   # Latest stable release binary (recommended)
./install.sh --main      # Latest main branch CI build or source (dev only)
./install.sh --local     # Build from your current local checkout
```

Both modes install `drizzle` to `~/.local/bin/drizzle` and enable `drizzle.service` under `systemd --user`.

### Runtime Requirements

- Wayland compositor supporting `wlr-layer-shell` (tested for `niri`)
- `libEGL` / OpenGL ES drivers (Mesa)
- `cargo` and `rustc` (only needed if compiling from source with `--local` or fallback `--main`)

## Lniri Integration

When `lniri` is installed (verified via `lniri validate`), `install.sh` adds the `drizzle-liquid` `layer-rule` directly to `~/.config/lniri/config.kdl` (or `$LNIRI_CONFIG` if set) without modifying `~/.config/niri/config.kdl`. If `lniri` is not detected, the installer warns that true compositor liquid glass requires `lniri`.

If you want to add or customize the dock rule manually in `~/.config/lniri/config.kdl` for `drizzle liquid`:

```kdl
layer-rule {
    match namespace="drizzle-liquid"
    geometry-corner-radius 48
    shadow {
        on
        softness 24
        spread 2
        offset x=0 y=6
        color "#00000044"
    }
    background-effect {
        blur true
        xray true
        liquid-glass {
            mode "kwin-glass"
            refraction-strength 3.8
            power-factor 3.2
            refraction-bevel-intensity 10.0
            refraction-offset-strength 9.0
            edge-thickness 0.22
            oklab-saturation 1.0
            fringing 0.20
            glow-weight 0.28
            edge-lighting 0.35
            saturation 1.15
            vibrancy 0.25
            adaptive-dim 0.0
            adaptive-boost 0.0
        }
    }
}
```

Then run `drizzle liquid` (and reload `lniri` if needed). Because `drizzle liquid` uses the dedicated `drizzle-liquid` namespace sized tightly to the dock pill, Lniri's `layer-rule` applies only to `drizzle liquid` and never affects other themes (`drizzle dark`, `drizzle blur`, `drizzle transparent`, etc.).

## CI and Releases

- **Path-filtered CI** (`.github/workflows/ci.yml`): Runs on pull requests and pushes to `main` only when Rust files (`src/**`, `Cargo.toml`, `Cargo.lock`) change. Documentation-only (`.md`) changes do not trigger Rust compilation.
- **Dev builds on `main`**: Merging or pushing Rust changes to `main` automatically compiles the release binary and updates the `dev-main` pre-release.
- **Release builds** (`.github/workflows/release.yml`): Publishing a new GitHub Release automatically compiles `drizzle-linux-x86_64` and attaches it with `SHA256SUMS.txt` and `drizzle.service` to the release.

## Usage: Settings App or CLI

You can manage `drizzle` either visually with the **Drizzle Settings** app or directly from your terminal with the `drizzle` CLI — both update the running dock live.

### Option 1: Drizzle Settings App (GUI)

Open **Drizzle Settings** directly from your application launcher, or run:

```bash
drizzle gui
# or
drizzle settings
```

The Settings app adapts automatically to your system Light and Dark theme and organizes every option into four panes:

- **Appearance**: Switch between all 7 themes (`Liquid`, `Liquid Glass Light`, `Liquid Glass Dark`, `Blur`, `Transparent`, `Total Dark`, `Total Light`), pick a custom solid dock background color, and toggle the 1px glass border for `Transparent`.
- **Layout**: Manage multiple independent bars (`Add Bar` / `Remove Bar`, e.g. `Bar 1` for `Pinned Only` and `Bar 2` for `Open Apps Only`), anchor each bar to `Bottom`, `Top`, `Left`, or `Right`, choose `Always Show`, `Smart Hide`, or `Auto Hide`, and configure multi-window grouping (`Badge Count` with custom badge color or `Separate Icons`).
- **Motion**: Adjust base icon size, hover magnification scale, launch bounce, and animation speed.
- **System**: Start, stop, or restart the dock daemon, toggle autostart on login, and pin or unpin applications.

### Option 2: CLI Commands

```text
drizzle -h                       Show help and all commands
drizzle gui                      Open the Drizzle Settings GUI (alias: settings)
drizzle liquid                   Switch to compositor Liquid Glass theme (default)
drizzle liquid light             Switch to Liquid Glass Light theme
drizzle liquid dark              Switch to Liquid Glass Dark theme
drizzle blur                     Switch to clean Blur theme
drizzle transparent -n border    Totally transparent dock with no border
drizzle transparent -y border    Totally transparent dock with a 1px glass border
drizzle dark                     Switch to Total Dark theme
drizzle light                    Switch to Total Light theme
drizzle pos <side>               Anchor dock to bottom, top, left, or right
drizzle always-show              Keep the dock always visible (default)
drizzle smart-hide           Enable smart auto-hide (hides when a window is open)
drizzle autohide             Enable auto-hide mode
drizzle grouping <mode>      Multi-window mode: 'badge' (default) or 'separate'
drizzle badge-color <hex>    Set top-right window count badge color (e.g. #ef4444)
drizzle bg-color <hex|off>     Set custom solid dock background color (e.g. #1e293b) or disable
drizzle filter <mode>        Bar content filter: all, pinned-only, open-only, workspace-focused
drizzle size <px>            Set base icon size (28 - 96)
drizzle magnify <scale|off>  Set magnification scale (e.g. 1.55) or off
drizzle bounce <on|off>      Toggle launch bounce animation
drizzle speed <multiplier>   Set animation speed (0.25 - 3.0)
drizzle pin <app_id>         Pin an app to the dock
drizzle unpin <app_id>       Unpin an app from the dock
drizzle start                Start the dock
drizzle stop                 Stop the dock
drizzle restart              Restart the dock
drizzle stop -r              Stop and disable autostart on reboot
drizzle start -r             Re-enable autostart on reboot and start
drizzle status               Print current dock status and configuration
drizzle reload               Reload ~/.config/drizzle/config.toml
drizzle update               Pull latest changes and reinstall
drizzle uninstall            Remove binary and systemd user unit
```

## Configuration

Configuration is stored in `~/.config/drizzle/config.toml` and updates automatically whenever you run CLI commands or pin/unpin apps from the dock.

```toml
theme = "liquid"
position = "bottom"
visibility = "always-show"
window_grouping = "badge"
badge_color = "#ef4444"
transparent_border = false
icon_size = 48.0
magnification_enabled = true
magnification_scale = 1.55
magnification_radius = 88.0
bounce_enabled = true
animation_speed = 1.0
bottom_margin = 10.0
icon_spacing = 10.0
pinned_apps = ["kitty", "firefox", "org.gnome.Nautilus"]
```

## License

MIT
