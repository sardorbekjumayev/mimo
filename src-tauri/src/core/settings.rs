use crate::security::credentials::config_dir;
use serde::{Deserialize, Serialize};
use std::fs;

/// Groq multimodal model used to look at screenshots. Override with `MIMO_VISION_MODEL`
/// or the `vision_model` field in `~/.config/mimo/settings.json` if Groq retires it.
pub const DEFAULT_VISION_MODEL: &str = "meta-llama/llama-4-scout-17b-16e-instruct";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    /// Lets Mimo look at the screen and control mouse/keyboard to carry out spoken tasks.
    pub screen_control: bool,
    pub vision_model: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            screen_control: true,
            vision_model: DEFAULT_VISION_MODEL.to_string(),
        }
    }
}

impl AppSettings {
    pub fn load() -> Self {
        let mut settings = config_dir()
            .map(|d| d.join("settings.json"))
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|raw| serde_json::from_str::<AppSettings>(&raw).ok())
            .unwrap_or_default();
        if let Ok(model) = std::env::var("MIMO_VISION_MODEL") {
            if !model.trim().is_empty() {
                settings.vision_model = model.trim().to_string();
            }
        }
        settings
    }

    pub fn save(&self) -> Result<(), String> {
        let dir = config_dir().ok_or_else(|| "Konfiguratsiya papkasi topilmadi".to_string())?;
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(dir.join("settings.json"), json).map_err(|e| e.to_string())
    }
}

/// Picks a vision-capable model from the ids Groq offers, other than `exclude`.
pub fn pick_vision_model(ids: &[String], exclude: &str) -> Option<String> {
    ["llama-4-scout", "llama-4-maverick", "vision", "-vl"]
        .iter()
        .find_map(|pref| {
            ids.iter()
                .find(|id| id.as_str() != exclude && id.to_lowercase().contains(pref))
                .cloned()
        })
}
