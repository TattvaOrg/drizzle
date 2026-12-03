use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct DesktopEntry {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub exec: Vec<String>,
    pub startup_wm_class: Option<String>,
    pub no_display: bool,
}

#[derive(Debug, Default)]
pub struct DesktopIndex {
    entries: HashMap<String, DesktopEntry>,
    wm_class_map: HashMap<String, String>,
}

impl DesktopIndex {
    pub fn load() -> Self {
        let mut index = Self::default();
        for dir in application_dirs() {
            if !dir.is_dir() {
                continue;
            }
            index.scan_dir(&dir, "");
        }
        index
    }

    fn scan_dir(&mut self, dir: &Path, prefix: &str) {
        let Ok(read_dir) = fs::read_dir(dir) else {
            return;
        };
        for entry in read_dir.flatten() {
            let path = entry.path();
            let file_name = entry.file_name().to_string_lossy().to_string();
            if path.is_dir() {
                let next_prefix = if prefix.is_empty() {
                    format!("{file_name}-")
                } else {
                    format!("{prefix}{file_name}-")
                };
                self.scan_dir(&path, &next_prefix);
                continue;
            }
            if path.extension().and_then(|s| s.to_str()) != Some("desktop") {
                continue;
            }
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default();
            let id = format!("{prefix}{stem}");
            if let Some(parsed) = parse_desktop_file(&path, &id) {
                if let Some(wm) = &parsed.startup_wm_class {
                    self.wm_class_map
                        .insert(wm.to_ascii_lowercase(), id.to_ascii_lowercase());
                }
                self.entries.insert(id.to_ascii_lowercase(), parsed);
            }
        }
    }

    pub fn resolve(&self, app_id: &str) -> Option<&DesktopEntry> {
        let key = app_id.trim().trim_end_matches(".desktop").to_ascii_lowercase();
        if let Some(entry) = self.entries.get(&key) {
            return Some(entry);
        }
        if let Some(mapped) = self.wm_class_map.get(&key) {
            if let Some(entry) = self.entries.get(mapped) {
                return Some(entry);
            }
        }
        if key == "org.tattva.drizzle.settings" {
            if let Some(entry) = self
                .entries
                .get("drizzle-settings")
                .or_else(|| self.entries.get("drizzle"))
            {
                return Some(entry);
            }
        }
        // Fallback: match last segment of reverse-DNS app_id (e.g. org.gnome.Nautilus -> nautilus)
        if let Some(short) = key.rsplit('.').next() {
            if let Some(entry) = self.entries.get(short) {
                return Some(entry);
            }
            for (k, v) in &self.entries {
                if k.rsplit('.').next() == Some(short) && !v.no_display {
                    return Some(v);
                }
            }
        }
        None
    }

    pub fn suggest_default_pins(&self) -> Vec<String> {
        let candidates = [
            "kitty",
            "alacritty",
            "foot",
            "wezterm",
            "firefox",
            "chromium",
            "google-chrome",
            "org.gnome.Nautilus",
            "thunar",
            "dolphin",
            "code",
            "spotify",
        ];
        let mut pins = Vec::new();
        for c in candidates {
            if let Some(entry) = self.resolve(c) {
                if !entry.no_display && !pins.iter().any(|p: &String| p.eq_ignore_ascii_case(&entry.id)) {
                    pins.push(entry.id.clone());
                }
            }
            if pins.len() >= 5 {
                break;
            }
        }
        pins
    }
}

fn application_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(data_home) = dirs::data_dir() {
        dirs.push(data_home.join("applications"));
    }
    if let Ok(xdg_data_dirs) = env::var("XDG_DATA_DIRS") {
        for part in xdg_data_dirs.split(':') {
            if !part.is_empty() {
                dirs.push(PathBuf::from(part).join("applications"));
            }
        }
    } else {
        dirs.push(PathBuf::from("/usr/local/share/applications"));
        dirs.push(PathBuf::from("/usr/share/applications"));
    }
    dirs
}

fn parse_desktop_file(path: &Path, id: &str) -> Option<DesktopEntry> {
    let content = fs::read_to_string(path).ok()?;
    let mut in_desktop_entry = false;
    let mut name: Option<String> = None;
    let mut icon: Option<String> = None;
    let mut exec_raw: Option<String> = None;
    let mut startup_wm_class: Option<String> = None;
    let mut no_display = false;
    let mut hidden = false;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_desktop_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_desktop_entry {
            continue;
        }
        let Some((key, val)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let val = val.trim();
        match key {
            "Name" => name = Some(val.to_string()),
            "Icon" => icon = Some(val.to_string()),
            "Exec" => exec_raw = Some(val.to_string()),
            "StartupWMClass" => startup_wm_class = Some(val.to_string()),
            "NoDisplay" => no_display = val.eq_ignore_ascii_case("true"),
            "Hidden" => hidden = val.eq_ignore_ascii_case("true"),
            _ => {}
        }
    }

    if hidden {
        return None;
    }
    let exec = exec_raw.map(|e| parse_exec(&e)).unwrap_or_default();
    Some(DesktopEntry {
        id: id.to_string(),
        name: name.unwrap_or_else(|| id.to_string()),
        icon,
        exec,
        startup_wm_class,
        no_display,
    })
}

fn parse_exec(raw: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut quote_char = '"';
    let mut escape = false;

    for ch in raw.chars() {
        if escape {
            cur.push(ch);
            escape = false;
            continue;
        }
        if ch == '\\' {
            escape = true;
            continue;
        }
        if in_quotes {
            if ch == quote_char {
                in_quotes = false;
            } else {
                cur.push(ch);
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            in_quotes = true;
            quote_char = ch;
            continue;
        }
        if ch.is_whitespace() {
            if !cur.is_empty() {
                if !is_field_code(&cur) {
                    args.push(cur.clone());
                }
                cur.clear();
            }
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() && !is_field_code(&cur) {
        args.push(cur);
    }
    args
}

fn is_field_code(token: &str) -> bool {
    matches!(
        token,
        "%f" | "%F" | "%u" | "%U" | "%d" | "%D" | "%n" | "%N" | "%i" | "%c" | "%k" | "%v" | "%m"
    )
}
