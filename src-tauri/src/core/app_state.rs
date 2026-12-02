use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

pub const COMPACT_WIDTH: f64 = 150.0;
pub const COMPACT_HEIGHT: f64 = 160.0;
pub const EXPANDED_WIDTH: f64 = 415.0;
pub const EXPANDED_HEIGHT: f64 = 490.0;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CharacterState {
    Idle,
    Active,
    Listening,
    Thinking,
    Working,
    Happy,
    Error,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct SavedPosition {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HorizontalSide {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VerticalSide {
    Top,
    Bottom,
}

#[derive(Debug)]
pub struct InnerState {
    pub character_state: CharacterState,
    pub menu_open: bool,
    pub menu_side: HorizontalSide,
    pub menu_vertical: VerticalSide,
    pub compact_position: Option<SavedPosition>,
}

pub struct AppState {
    pub inner: Mutex<InnerState>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            inner: Mutex::new(InnerState {
                character_state: CharacterState::Idle,
                menu_open: false,
                menu_side: HorizontalSide::Left,
                menu_vertical: VerticalSide::Top,
                compact_position: load_saved_position(),
            }),
        }
    }
}

fn position_file_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("mimo").join("window.json"))
}

pub fn load_saved_position() -> Option<SavedPosition> {
    let path = position_file_path()?;
    let contents = fs::read_to_string(path).ok()?;
    serde_json::from_str::<SavedPosition>(&contents).ok()
}

pub fn persist_position(pos: SavedPosition) {
    let Some(path) = position_file_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string(&pos) {
        let _ = fs::write(path, json);
    }
}
