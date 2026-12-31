use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::core::models::AudioQuality;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppearanceSettings {
    pub theme: String,
    pub accent_color: String,
    pub accent_from_cover: bool,
    pub background_pattern: String,
    pub font_family: String,
    pub density: String,
    pub border_radius: String,
    pub ui_scale: f32,
    pub auto_scale: bool,
    pub snowfall: bool,
    pub hidden_nav_items: Vec<String>,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: "apple-dark".to_string(),
            accent_color: "#fa2d48".to_string(),
            accent_from_cover: false,
            background_pattern: "none".to_string(),
            font_family: "system".to_string(),
            density: "compact".to_string(),
            border_radius: "sharp".to_string(),
            ui_scale: 1.05,
            auto_scale: true,
            snowfall: false,
            hidden_nav_items: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ContentSettings {
    pub hide_podcasts_and_audiobooks: bool,
    pub audio_quality: AudioQuality,
    pub cache_limit_mb: u64,
}

impl Default for ContentSettings {
    fn default() -> Self {
        Self {
            hide_podcasts_and_audiobooks: true,
            audio_quality: AudioQuality::Lossless,
            cache_limit_mb: 1024,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AudioSettings {
    pub output_device: Option<String>,
    pub eq_enabled: bool,
    pub eq_bands: [f32; 10],
    pub preamp_db: f32,
    pub crossfade_ms: u32,
    pub normalize_volume: bool,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            output_device: None,
            eq_enabled: false,
            eq_bands: [0.0; 10],
            preamp_db: 0.0,
            crossfade_ms: 0,
            normalize_volume: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct IntegrationSettings {
    pub discord_rpc_enabled: bool,
    pub discord_client_id: String,
    pub minimize_to_tray: bool,
    pub global_hotkeys_enabled: bool,
}

impl Default for IntegrationSettings {
    fn default() -> Self {
        Self {
            discord_rpc_enabled: true,
            discord_client_id: "1587325669983920230".to_string(),
            minimize_to_tray: true,
            global_hotkeys_enabled: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub appearance: AppearanceSettings,
    pub content: ContentSettings,
    pub audio: AudioSettings,
    pub integrations: IntegrationSettings,
}

pub struct ConfigManager {
    path: PathBuf,
    settings: Mutex<AppSettings>,
}

impl ConfigManager {
    pub fn load_or_default(path: PathBuf) -> Self {
        let mut loaded = fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<AppSettings>(&raw).ok())
            .unwrap_or_default();

        if loaded.integrations.discord_client_id.trim().is_empty()
            || loaded.integrations.discord_client_id == "1322792488816906240"
        {
            loaded.integrations.discord_client_id = "1587325669983920230".to_string();
        }

        Self {
            path,
            settings: Mutex::new(loaded),
        }
    }

    pub fn get(&self) -> AppSettings {
        self.settings
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn update(&self, next: AppSettings) -> Result<AppSettings, String> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed to create config dir: {e}"))?;
        }
        let json = serde_json::to_string_pretty(&next)
            .map_err(|e| format!("Failed to serialize settings: {e}"))?;
        fs::write(&self.path, json).map_err(|e| format!("Failed to write settings file: {e}"))?;

        let mut guard = self
            .settings
            .lock()
            .map_err(|_| "Settings lock poisoned".to_string())?;
        *guard = next.clone();
        Ok(next)
    }
}
