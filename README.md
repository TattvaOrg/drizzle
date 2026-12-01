# drizzle

A lightweight, low-RAM, macOS-inspired Liquid Glass dock for Wayland, built in Rust with native `niri` IPC and OpenGL ES shaders.

## Features

- **Ultra-Low Memory Footprint**: Built directly on `smithay-client-toolkit`, `wayland-egl`, and OpenGL ES 2.0 (`glow`), avoiding heavy GUI toolkits or JavaScript runtimes.
- **Four Built-In Themes**:
  - `liquid-light` (Ultraclear bright frosted glass with directional specular rim and inner edge refraction)
  - `liquid-dark` (Ultraclear smoked dark glass with translucent rim highlight)
  - `total-dark` (Solid deep obsidian matte dock)
  - `total-light` (Solid crisp alabaster light dock)
- **macOS-Style Smooth Animations**:
  - Frame-rate-independent Gaussian hover magnification wave
  - Damped launch bounce animation
  - Critically damped spring slide for Smart Auto-Hide and Auto-Hide
  - Floating glass tooltip pill above hovered icons
  - Active and focused window indicator dots
  - Right-click context menu (Launch / New Window, Pin / Unpin, Close Window)
- **Native niri Integration**: Connects directly to `$NIRI_SOCKET` event stream for instant window tracking, focus switching, and smart overlap detection.
- **Full CLI Control**: Live-reloads themes, animations, pins, and visibility over a UNIX socket without restarting the dock.

## Installation

### Requirements

- `cargo` and `rustc`
- Wayland compositor supporting `wlr-layer-shell` (tested for `niri`)
- `libEGL` / OpenGL ES drivers (Mesa)

### Build and Install

```bash
git clone https://github.com/TattvaOrg/drizzle.git
cd drizzle
./install.sh
```

This builds `drizzle` in release mode, installs it to `~/.local/bin/drizzle`, and installs the `drizzle.service` systemd user unit.

## CLI Usage

```text
drizzle -h                   Show help and all commands
drizzle liquid light         Switch to Liquid Glass Light theme
drizzle liquid dark          Switch to Liquid Glass Dark theme
drizzle dark                 Switch to Total Dark theme
drizzle light                Switch to Total Light theme
drizzle autohide             Enable auto-hide mode
drizzle smart-hide           Enable smart auto-hide (default)
drizzle always-show          Keep the dock always visible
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
theme = "liquid-dark"
visibility = "smart-hide"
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
