use crate::ai::groq::KeyCheck;
use crate::security::credentials::{
    clean_key, clear_api_key, mask_key, resolve_key, save_api_key as store_api_key, KeyKind,
};
use crate::voice::listener::{stop_hands_free_listener, VoiceRuntime};
use serde::Serialize;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Manager};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyInfo {
    pub configured: bool,
    /// Shortened key, e.g. `gsk_…a1b2`. The full key never leaves the backend.
    pub masked: Option<String>,
    /// "settings" | "env" | "dotenv"
    pub source: Option<&'static str>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeysStatus {
    pub groq: ApiKeyInfo,
    pub uzbekvoice: ApiKeyInfo,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyActionResult {
    pub message: String,
    /// `Some(true)` verified with the provider, `Some(false)` could not verify, `None` not verifiable.
    pub verified: Option<bool>,
    pub status: ApiKeysStatus,
}

fn key_info(kind: KeyKind) -> ApiKeyInfo {
    match resolve_key(kind) {
        Some(k) => ApiKeyInfo {
            configured: true,
            masked: Some(mask_key(&k.value)),
            source: Some(k.source.as_str()),
        },
        None => ApiKeyInfo {
            configured: false,
            masked: None,
            source: None,
        },
    }
}

fn current_status() -> ApiKeysStatus {
    ApiKeysStatus {
        groq: key_info(KeyKind::Groq),
        uzbekvoice: key_info(KeyKind::UzbekVoice),
    }
}

#[tauri::command]
pub fn get_api_keys_status() -> ApiKeysStatus {
    current_status()
}

/// Saves (or replaces) an API key. Groq keys are verified against Groq first, so a
/// mistyped key is rejected instead of silently breaking voice commands.
/// The new key is used by the very next request; no restart is needed.
#[tauri::command]
pub async fn save_api_key(
    app: AppHandle,
    kind: String,
    api_key: String,
) -> Result<ApiKeyActionResult, String> {
    let kind = KeyKind::parse(&kind)?;
    let cleaned = clean_key(&api_key)?;

    let (message, verified) = match kind {
        KeyKind::Groq => {
            let groq = app.state::<VoiceRuntime>().groq.clone();
            match groq.verify_key(&cleaned).await {
                KeyCheck::Valid => ("Groq kaliti tekshirildi va saqlandi".to_string(), Some(true)),
                KeyCheck::Rejected => {
                    return Err("Groq bu kalitni qabul qilmadi. Kalitni tekshiring.".to_string());
                }
                KeyCheck::Unknown(why) => (
                    format!("Groq kaliti saqlandi, lekin tekshirib bo'lmadi ({why})"),
                    Some(false),
                ),
            }
        }
        KeyKind::UzbekVoice => ("UzbekVoice kaliti saqlandi".to_string(), None),
    };

    store_api_key(kind, &cleaned)?;

    Ok(ApiKeyActionResult {
        message,
        verified,
        status: current_status(),
    })
}

/// Removes the key saved from Settings. A key supplied through the environment stays active.
#[tauri::command]
pub fn clear_saved_api_key(app: AppHandle, kind: String) -> Result<ApiKeyActionResult, String> {
    let kind = KeyKind::parse(&kind)?;
    clear_api_key(kind)?;

    let status = current_status();
    let still_set = match kind {
        KeyKind::Groq => status.groq.configured,
        KeyKind::UzbekVoice => status.uzbekvoice.configured,
    };

    // Without a voice key the always-on listener can only fail; stop it.
    if kind == KeyKind::UzbekVoice
        && !still_set
        && app
            .state::<VoiceRuntime>()
            .hands_free_running
            .load(Ordering::Relaxed)
    {
        stop_hands_free_listener(&app);
    }

    let message = if still_set {
        "Saqlangan kalit o'chirildi. Muhit (env/.env) kaliti hali faol.".to_string()
    } else {
        "Kalit o'chirildi".to_string()
    };

    Ok(ApiKeyActionResult {
        message,
        verified: None,
        status,
    })
}
