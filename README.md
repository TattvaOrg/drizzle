<div align=center>

<img src="assets/drizzle.svg" width="76" alt="drizzle logo" />

# drizzle

[![CI](https://img.shields.io/github/actions/workflow/status/TattvaOrg/drizzle/ci.yml?branch=main&style=flat-square&label=CI)](https://github.com/TattvaOrg/drizzle/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/TattvaOrg/drizzle?style=flat-square&color=38bdf8)](https://github.com/TattvaOrg/drizzle/releases)
[![Rust](https://img.shields.io/badge/Rust-2021-f97316?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Wayland](https://img.shields.io/badge/Wayland-wlr--layer--shell-2563eb?style=flat-square)](https://wayland.freedesktop.org/)
[![Low RAM](https://img.shields.io/badge/Low_RAM_Mode-~6.8_MB_PSS-16a34a?style=flat-square)](#features)
[![License](https://img.shields.io/github/license/TattvaOrg/drizzle?style=flat-square)](LICENSE)

<br>

<img width="300" alt="drizzle-liquid" src="https://github.com/user-attachments/assets/28d848e3-66fc-4f63-a4d7-c8667e0c1006" /> <br>
<img width="300" alt="drizzle" src="https://github.com/user-attachments/assets/c96aa450-bd92-4361-b2d0-0c90fb7722a5" /> 
<img width="300" alt="drizzle-line" src="https://github.com/user-attachments/assets/3738197e-6067-476e-97b6-cc77b5938a50" /> <br>
<img width="300" alt="drizzle-forested" src="https://github.com/user-attachments/assets/d6922039-6b2c-41a0-86ff-3d4471575887" />
<img width="300" alt="drizzle-dark" src="https://github.com/user-attachments/assets/89aacb2d-4cc1-4376-9d74-ec277c9d991a" />

</div>

> A lightweight, low-RAM, Liquid Glass dock for Wayland, built in Rust with native `niri` IPC and OpenGL ES shaders.

## Features

- **Ultra-Low Memory Footprint & Low RAM Mode**:
  - **Split GUI Binary**: The GTK4/libadwaita Settings app lives in a separate `drizzle-gui` binary, so the background `drizzle` daemon never loads GTK, Adwaita, Cairo, or Pango when Settings is closed.
  - **Ultra-Low RAM Mode** (`drizzle low-ram on` or **Settings → System → Low RAM Mode**): Automatically switches to a pure CPU `wl_shm` (`tiny-skia`) renderer with no EGL/OpenGL ES or screencopy, 64px icon rasterization, lazy font loading, and `malloc_trim(0)` — measured at **~6.8 MB PSS** (**~2.2 MB private dirty**, **~10.4 MB RSS**) with 10 apps on the dock.
  - **Non-Destructive & Customizable**: Turning Low RAM Mode off immediately restores your previous theme, animations, and applets. When enabled, an expandable dropdown lets you selectively re-enable **Hover Magnification & Bounce Animations**, **Hover Tooltips & Window Preview Popovers**, **Bar Applets**, **High-Res Icons (128px)**, or **GPU / Liquid Glass & Blur**.
  - **GPU Mode (`Liquid Glass` / `Blur`)**: Backdrop capture buffers and GPU textures are allocated lazily and automatically freed when switching away or after 3 seconds of being auto-hidden.
- **Four Built-In Themes + Custom Color Layer** : **Liquid (Compositor)** **Liquid Glass** **Blur** **Transparent**
<!--
| Theme | CLI / Config Name | Description |
| --- | --- | --- |
| **Liquid (Compositor)** | `liquid` | Default transparent capsule for `lniri` `layer-rule` liquid-glass shaders |
| **Liquid Glass** | `liquid-glass` | macOS-style adaptive refractive glass with meniscus dispersion, cursor glint, and live GPU tuning |
| **Blur** | `blur` | Clean smooth blurred backdrop without edge highlights |
| **Transparent** | `transparent` | Clear background with optional 1px glass border (`-y border` / `-n border`) |
-->
- **Liquid Glass Tuning & Monochrome Glass Icons** *(0 extra RAM — runs on GPU)*:
  - Tune **Lens Refraction**, **Chromatic Dispersion**, **Frost Diffusion**, **Glass Tint**, **Specular Rim & Bevel** (with interactive cursor glint), and **Corner Roundness** live in **Drizzle Settings**.
  - Toggle **Monochrome Glass Icons** to transform your existing app icons into translucent silver-glass squircles on the GPU without creating extra PNGs.
- **Custom Solid or Semi-Transparent Background**:
  - Pick any color for any bar, and optionally enable **Semi-Transparent Layer** with a **Color Thickness** slider (`0.05`–`0.95`) so your chosen color blends over the dock background.
- **Multi-Bar Positions & Corner Alignment**:
  - Anchor independent bars to `bottom`, `top`, `left`, or `right`, and align each bar to `Center`, `Left`/`Right` (for Top/Bottom) or `Top`/`Bottom` (for Left/Right) corners.
- **Dock Applets**:
  - Add compact live widgets to any bar from the **Applets** tab: **App Launcher**, **Clock** (click to toggle 12h/24h), and **System Monitor** (live CPU & RAM % from `/proc`).
- **Persistent App Reordering & Smooth Animations**:
  - Rearrange open or pinned apps right from the dock's right-click menu (**Move Left / Right** or **Move Up / Down**) or in **Drizzle Settings**, automatically persisting their sequence in `config.toml`.
  - Frame-rate-independent Gaussian hover magnification, damped launch bounce, Smart Auto-Hide / Auto-Hide springs, floating glass tooltips, and window-switcher popovers.
- **Native niri Integration**: Connects directly to `$NIRI_SOCKET` event stream for instant window tracking, focus switching, and smart overlap detection.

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

## Themes & Low RAM Showcase

<div align="center">

| Theme | Dock Preview |
| --- | --- |
| **Liquid Glass** | <img width="540" alt="Liquid Glass" src="assets/theme-liquid-glass.png" /> |
| **Liquid Glass (Inverse Glass Icons)** | <img width="540" alt="Liquid Glass Inverse Icons" src="assets/theme-glass-icons-inverse.png" /> |
| **Blur** | <img width="540" alt="Blur" src="assets/theme-blur.png" /> |
| **Total Dark** | <img width="540" alt="Total Dark" src="assets/theme-total-dark.png" /> |
| **Total Light** | <img width="540" alt="Total Light" src="assets/theme-total-light.png" /> |
| **Transparent (Border)** | <img width="540" alt="Transparent Border" src="assets/theme-transparent.png" /> |
| **Ultra-Low RAM Mode** *(CPU `wl_shm`, ~6.8 MB PSS)* | <img width="540" alt="Ultra-Low RAM Mode" src="assets/theme-low-ram.png" /> |

</div>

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

Both modes install `drizzle` and `drizzle-gui` to `~/.local/bin/` and enable `drizzle.service` under `systemd --user`.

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

Then run `drizzle liquid` (and reload `lniri` if needed). Because `drizzle liquid` uses the dedicated `drizzle-liquid` namespace sized tightly to the dock pill, Lniri's `layer-rule` applies only to `drizzle liquid` and never affects other themes (`drizzle liquid glass`, `drizzle blur`, `drizzle transparent`, etc.).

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

The Settings app adapts automatically to your system Light and Dark theme and organizes every option into five panes:

| Pane | Controls |
| --- | --- |
| **Appearance** | Switch themes (`Liquid`, `Liquid Glass`, `Blur`, `Transparent`), tune **Liquid Glass** (refraction, dispersion, frost, tint, rim, roundness, **Monochrome Glass Icons**), configure **Custom Background** (solid or **Semi-Transparent Layer** + **Color Thickness**), and toggle the 1px border for `Transparent`. |
| **Layout** | Manage multiple independent bars (`+ Add New Bar` / rename / delete), choose **Screen Position** (`Bottom`, `Top`, `Left`, `Right`) and **Bar Alignment** (`Center`, `Left`/`Right`, `Top`/`Bottom`), set visibility (`Always Show`, `Smart Hide`, `Auto Hide`), and configure multi-window grouping (`Badge Count` or `Separate Icons`). |
| **Motion** | Adjust base icon size, hover magnification scale, launch bounce, and animation speed. |
| **Applets** | Enable or disable **App Launcher**, **Clock**, and **System Monitor** widgets per bar. |
| **System** | Toggle **Low RAM Mode** (with expandable checkboxes for Animations, Tooltips, Applets, High-Res Icons, and GPU/Glass), start/stop/restart the dock daemon, toggle autostart on login, and pin, unpin, or reorder (`Move Up` / `Move Down`) applications. |

### Option 2: CLI Commands

| Command | Description |
| --- | --- |
| `drizzle -h` | Show help and all commands |
| `drizzle gui` | Open the Drizzle Settings GUI (alias: `settings`) |
| `drizzle liquid` | Switch to compositor Liquid theme (default) |
| `drizzle liquid glass` | Switch to client-side adaptive Liquid Glass theme |
| `drizzle blur` | Switch to clean Blur theme |
| `drizzle transparent -n border` | Totally transparent dock with no border |
| `drizzle transparent -y border` | Totally transparent dock with a 1px glass border |
| `drizzle pos <side>` | Anchor dock to `bottom`, `top`, `left`, or `right` |
| `drizzle always-show` | Keep the dock always visible (default) |
| `drizzle smart-hide` | Enable smart auto-hide (hides when a window is open) |
| `drizzle autohide` | Enable auto-hide mode |
| `drizzle grouping <mode>` | Multi-window mode: `badge` (default) or `separate` |
| `drizzle badge-color <hex>` | Set top-right window count badge color (e.g. `#ef4444`) |
| `drizzle bg-color <hex\|off>` | Set custom dock background color (e.g. `#1e293b`) or disable |
| `drizzle filter <mode>` | Bar content filter: `all`, `pinned-only`, `open-only`, `workspace-focused` |
| `drizzle size <px>` | Set base icon size (`28`–`96`) |
| `drizzle magnify <scale\|off>` | Set magnification scale (e.g. `1.55`) or `off` |
| `drizzle bounce <on\|off>` | Toggle launch bounce animation |
| `drizzle low-ram <on\|off>` | Toggle Ultra-Low RAM Mode (CPU `wl_shm`, restores previous config on `off`) |
| `drizzle speed <multiplier>` | Set animation speed (`0.25`–`3.0`) |
| `drizzle pin <app_id>` | Pin an app to the dock |
| `drizzle unpin <app_id>` | Unpin an app from the dock |
| `drizzle start` / `stop` / `restart` | Control the `drizzle` systemd user service |
| `drizzle stop -r` / `start -r` | Disable or re-enable autostart on reboot |
| `drizzle status` | Print current dock status and configuration |
| `drizzle reload` | Reload `~/.config/drizzle/config.toml` |
| `drizzle update` / `uninstall` | Update or remove `drizzle` and its systemd user unit |

## Configuration

Configuration is stored in `~/.config/drizzle/config.toml` and updates automatically whenever you use **Drizzle Settings**, run CLI commands, or pin/reorder apps from the dock.

```toml
theme = "liquid-glass"
position = "bottom"
alignment = "center"
visibility = "always-show"
window_grouping = "badge"
badge_color = "#ef4444"
transparent_border = false
custom_bg_enabled = false
custom_bg_color = "#18181b"
custom_bg_semi_transparent = false
custom_bg_opacity = 0.45
icon_size = 48.0
magnification_enabled = true
magnification_scale = 1.55
magnification_radius = 88.0
bounce_enabled = true
animation_speed = 1.0
bottom_margin = 10.0
icon_spacing = 10.0
applets = []
pinned_apps = ["kitty", "firefox", "org.gnome.Nautilus"]
low_ram_mode = false

[low_ram_options]
animations = false
tooltips = false
applets = false
high_res_icons = false
gpu_glass = false

[liquid_glass]
refraction = 0.65
dispersion = 0.45
frost = 0.25
tint = 0.28
rim = 0.85
roundness = 0.95
glass_icons = false
```

## License

MIT
