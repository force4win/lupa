//! Persists appearance state (theme + contrast) in `lupa.cfg` next to the exe.

use crate::theme::Theme;
use std::path::PathBuf;

pub struct Appearance {
    pub theme: Theme,
    pub enhanced: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: Theme::Signal,
            enhanced: true,
        }
    }
}

fn config_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.parent()?.join("lupa.cfg"))
}

pub fn load() -> Appearance {
    let Some(path) = config_path() else {
        return Appearance::default();
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Appearance::default();
    };
    let mut out = Appearance::default();
    for line in text.lines() {
        let line = line.trim();
        if let Some(v) = line.strip_prefix("theme=") {
            out.theme = match v.trim().to_ascii_lowercase().as_str() {
                "glass" => Theme::Glass,
                "precision" => Theme::Precision,
                _ => Theme::Signal,
            };
        }
        if let Some(v) = line.strip_prefix("contrast=") {
            out.enhanced = v.trim() != "0";
        }
    }
    out
}

pub fn save(theme: Theme, enhanced: bool) {
    let Some(path) = config_path() else {
        return;
    };
    let name = match theme {
        Theme::Signal => "signal",
        Theme::Glass => "glass",
        Theme::Precision => "precision",
    };
    let body = format!(
        "theme={name}\ncontrast={}\n",
        if enhanced { 1 } else { 0 }
    );
    let _ = std::fs::write(&path, body);
}
