//! Persisted application settings (serde + serde_json).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Settings {
    #[serde(default)]
    pub recent_files: Vec<String>,
    #[serde(default)]
    pub recent_projects: Vec<String>,
    #[serde(default)]
    pub favorites: Vec<String>,
    #[serde(default)]
    pub custom_words: Vec<String>,
    /// "blue" | "silver" | "olive"
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_code_size")]
    pub code_font_size: f32,
    #[serde(default = "default_true")]
    pub show_line_numbers: bool,
    #[serde(default)]
    pub autosave: bool,
    #[serde(default = "default_true")]
    pub show_folders: bool,
    #[serde(default = "default_true")]
    pub show_task_pane: bool,
    #[serde(default)]
    pub window_size: Option<[f32; 2]>,
    #[serde(default)]
    pub last_dialog_dir: String,
}

fn default_theme() -> String {
    "blue".to_owned()
}
fn default_code_size() -> f32 {
    13.0
}
fn default_true() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            recent_files: Vec::new(),
            recent_projects: Vec::new(),
            favorites: Vec::new(),
            custom_words: Vec::new(),
            theme: default_theme(),
            code_font_size: default_code_size(),
            show_line_numbers: true,
            autosave: false,
            show_folders: true,
            show_task_pane: true,
            window_size: None,
            last_dialog_dir: String::new(),
        }
    }
}

impl Settings {
    pub fn config_path() -> Option<PathBuf> {
        #[cfg(target_os = "windows")]
        let base = std::env::var("APPDATA").ok().map(PathBuf::from);
        #[cfg(not(target_os = "windows"))]
        let base = std::env::var("XDG_CONFIG_HOME")
            .ok()
            .map(PathBuf::from)
            .or_else(|| std::env::var("HOME").ok().map(|h| PathBuf::from(h).join(".config")));
        base.map(|b| b.join("FrontPage2003Reborn").join("settings.json"))
    }

    pub fn load() -> Self {
        match Self::config_path().and_then(|p| std::fs::read_to_string(p).ok()) {
            Some(text) => serde_json::from_str(&text).unwrap_or_default(),
            None => Self::default(),
        }
    }

    pub fn save(&self) {
        if let Some(path) = Self::config_path() {
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if let Ok(json) = serde_json::to_string_pretty(self) {
                let _ = std::fs::write(path, json);
            }
        }
    }

    pub fn push_recent_file(&mut self, path: &str) {
        self.recent_files.retain(|p| p != path);
        self.recent_files.insert(0, path.to_owned());
        self.recent_files.truncate(10);
    }

    pub fn push_recent_project(&mut self, path: &str) {
        self.recent_projects.retain(|p| p != path);
        self.recent_projects.insert(0, path.to_owned());
        self.recent_projects.truncate(10);
    }

    pub fn is_favorite(&self, name: &str) -> bool {
        self.favorites.iter().any(|f| f == name)
    }

    pub fn toggle_favorite(&mut self, name: &str) {
        if self.is_favorite(name) {
            self.favorites.retain(|f| f != name);
        } else {
            self.favorites.push(name.to_owned());
        }
    }

    pub fn add_word(&mut self, word: &str) {
        if !self.custom_words.iter().any(|w| w == word) {
            self.custom_words.push(word.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_roundtrip() {
        let s = Settings::default();
        let json = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.theme, "blue");
        assert!(back.show_line_numbers);
    }

    #[test]
    fn favorites_toggle() {
        let mut s = Settings::default();
        s.toggle_favorite("btn_home.gif");
        assert!(s.is_favorite("btn_home.gif"));
        s.toggle_favorite("btn_home.gif");
        assert!(!s.is_favorite("btn_home.gif"));
    }
}
