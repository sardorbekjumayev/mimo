use crate::core::app_state::{AppState, CharacterState};
use crate::desktop::telegram::{
    delete_contact, dispatch_telegram_message, load_contacts, save_contact, ContactEntry,
    PendingTelegram,
};
use crate::security::credentials::{
    has_groq_api_key, has_uzbekvoice_api_key, load_uzbekvoice_api_key, save_groq_api_key,
    save_uzbekvoice_api_key,
};
use crate::voice::audio::{capture_single_utterance, play_wav_bytes};
use crate::voice::listener::{
    emit_voice_status, handle_user_command, process_utterance, start_hands_free_listener,
    stop_hands_free_listener, VoiceRuntime,
};
use serde::Serialize;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceActionResponse {
    pub heard: String,
    pub reply: String,
    pub succeeded: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceConfigStatus {
    pub api_key_configured: bool,
    pub groq_key_configured: bool,
    pub hands_free: bool,
    pub dictation_mode: bool,
}

#[tauri::command]
pub fn get_voice_status(runtime: State<'_, VoiceRuntime>) -> VoiceConfigStatus {
    VoiceConfigStatus {
        api_key_configured: has_uzbekvoice_api_key(),
        groq_key_configured: has_groq_api_key(),
        hands_free: runtime.hands_free_running.load(Ordering::Relaxed),
        dictation_mode: runtime.dictation_mode.load(Ordering::Relaxed),
    }
}

#[tauri::command]
pub fn set_voice_api_key(api_key: String) -> Result<bool, String> {
    save_uzbekvoice_api_key(&api_key)?;
    Ok(true)
}

#[tauri::command]
pub fn set_groq_api_key(api_key: String) -> Result<bool, String> {
    save_groq_api_key(&api_key)?;
    Ok(true)
}

#[tauri::command]
pub fn set_hands_free_listening(
    app: AppHandle,
    enabled: bool,
    tts_model: Option<String>,
) -> Result<bool, String> {
    if enabled {
        let model = tts_model.unwrap_or_else(|| "sevinch".to_string());
        start_hands_free_listener(app, model)?;
        Ok(true)
    } else {
        stop_hands_free_listener(&app);
        Ok(false)
    }
}

#[tauri::command]
pub fn set_dictation_mode(
    app: AppHandle,
    enabled: bool,
    tts_model: Option<String>,
) -> Result<bool, String> {
    let runtime = app.state::<VoiceRuntime>();
    runtime.dictation_mode.store(enabled, Ordering::SeqCst);
    if enabled && !runtime.hands_free_running.load(Ordering::Relaxed) {
        let model = tts_model.unwrap_or_else(|| "sevinch".to_string());
        start_hands_free_listener(app.clone(), model)?;
    }
    let msg = if enabled {
        "Yozib borish (Diktovka) yoqildi — kursorni qo'yib gapiravering."
    } else {
        "Yozib borish o'chirildi."
    };
    emit_voice_status(&app, "idle", None, Some(msg.to_string()), CharacterState::Idle);
    Ok(enabled)
}

#[tauri::command]
pub async fn listen_and_act(
    app: AppHandle,
    tts_model: Option<String>,
) -> Result<VoiceActionResponse, String> {
    let runtime = app.state::<VoiceRuntime>();
    if runtime
        .busy
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("Mimo hozir band, biroz kuting".to_string());
    }

    let model = tts_model.unwrap_or_else(|| "sevinch".to_string());
    emit_voice_status(
        &app,
        "listening",
        None,
        Some("Gapiring, eshitmoqdaman...".to_string()),
        CharacterState::Listening,
    );

    let capture_res = capture_single_utterance(7000).await;
    let res = match capture_res {
        Ok(wav) => process_utterance(&app, wav, false, &model).await,
        Err(err) => {
            emit_voice_status(&app, "error", None, Some(err.clone()), CharacterState::Error);
            Err(err)
        }
    };

    app.state::<VoiceRuntime>()
        .busy
        .store(false, Ordering::SeqCst);

    let (heard, outcome) = res?;
    Ok(VoiceActionResponse {
        heard,
        reply: outcome.reply,
        succeeded: outcome.succeeded,
    })
}

#[tauri::command]
pub async fn speak_text(
    app: AppHandle,
    text: String,
    tts_model: Option<String>,
) -> Result<(), String> {
    let clean = text.trim();
    if clean.is_empty() {
        return Err("Matn bo'sh".to_string());
    }
    let api_key = load_uzbekvoice_api_key()
        .ok_or_else(|| "UZBEKVOICE_API_KEY sozlanmagan".to_string())?;
    let model = tts_model.unwrap_or_else(|| "sevinch".to_string());
    let client = app.state::<VoiceRuntime>().client.clone();

    emit_voice_status(
        &app,
        "speaking",
        None,
        Some(clean.to_string()),
        CharacterState::Happy,
    );

    let wav = client.text_to_speech(&api_key, clean, &model).await?;
    play_wav_bytes(&wav).await?;

    let fallback = if app
        .state::<AppState>()
        .inner
        .lock()
        .map(|g| g.menu_open)
        .unwrap_or(false)
    {
        CharacterState::Active
    } else {
        CharacterState::Idle
    };
    emit_voice_status(&app, "idle", None, Some(clean.to_string()), fallback);
    Ok(())
}

#[tauri::command]
pub async fn run_text_command(
    app: AppHandle,
    command_text: String,
    speak_reply: Option<bool>,
    tts_model: Option<String>,
) -> Result<VoiceActionResponse, String> {
    let model = tts_model.unwrap_or_else(|| "sevinch".to_string());
    let outcome = handle_user_command(&app, &command_text, speak_reply.unwrap_or(true), &model).await;
    Ok(VoiceActionResponse {
        heard: command_text,
        reply: outcome.reply,
        succeeded: outcome.succeeded,
    })
}

#[tauri::command]
pub async fn confirm_telegram_send(
    app: AppHandle,
    recipient: String,
    username: Option<String>,
    phone: Option<String>,
    message: String,
    save_alias: Option<bool>,
) -> Result<String, String> {
    if let Ok(mut g) = app.state::<VoiceRuntime>().pending_telegram.lock() {
        *g = None;
    }
    let _ = app.emit("telegram://confirm", Option::<PendingTelegram>::None);

    if save_alias.unwrap_or(false)
        && (username.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false)
            || phone.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false))
    {
        let _ = save_contact(ContactEntry {
            name: recipient.clone(),
            username: username.clone(),
            phone: phone.clone(),
        });
    }

    dispatch_telegram_message(
        &app,
        &recipient,
        username.as_deref(),
        phone.as_deref(),
        &message,
    )
    .await
}

#[tauri::command]
pub fn cancel_telegram_send(app: AppHandle) {
    if let Ok(mut g) = app.state::<VoiceRuntime>().pending_telegram.lock() {
        *g = None;
    }
    let _ = app.emit("telegram://confirm", Option::<PendingTelegram>::None);
}

#[tauri::command]
pub fn get_telegram_contacts() -> Vec<ContactEntry> {
    load_contacts()
}

#[tauri::command]
pub fn save_telegram_contact(
    name: String,
    username: Option<String>,
    phone: Option<String>,
) -> Result<Vec<ContactEntry>, String> {
    save_contact(ContactEntry {
        name,
        username,
        phone,
    })
}

#[tauri::command]
pub fn delete_telegram_contact(name: String) -> Result<Vec<ContactEntry>, String> {
    delete_contact(&name)
}
