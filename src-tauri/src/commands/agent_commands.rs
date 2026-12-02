use crate::agent::{AgentConfirm, DiagItem};
use crate::core::settings::AppSettings;
use crate::voice::listener::VoiceRuntime;
use serde::Serialize;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSettingsStatus {
    pub screen_control: bool,
    pub vision_model: String,
}

fn current() -> AgentSettingsStatus {
    let s = AppSettings::load();
    AgentSettingsStatus {
        screen_control: s.screen_control,
        vision_model: s.vision_model,
    }
}

#[tauri::command]
pub fn get_agent_settings() -> AgentSettingsStatus {
    current()
}

#[tauri::command]
pub fn set_screen_control(app: AppHandle, enabled: bool) -> Result<AgentSettingsStatus, String> {
    let mut settings = AppSettings::load();
    settings.screen_control = enabled;
    settings.save()?;
    if !enabled {
        // Turning the feature off also stops a task that is running right now.
        stop_agent(app);
    }
    Ok(current())
}

/// Asks the running screen task to stop at its next checkpoint (also denies a pending confirmation).
#[tauri::command]
pub fn stop_agent(app: AppHandle) {
    let rt = app.state::<VoiceRuntime>();
    rt.agent_cancel.store(true, Ordering::SeqCst);
    if let Ok(mut g) = rt.pending_agent.lock() {
        *g = None; // dropping the sender denies the pending step
    }
    let _ = app.emit("agent://confirm", Option::<AgentConfirm>::None);
}

/// The user's answer to the agent's "is this risky step OK?" question.
#[tauri::command]
pub fn answer_agent_confirm(app: AppHandle, allow: bool) {
    let rt = app.state::<VoiceRuntime>();
    let sender = rt.pending_agent.lock().ok().and_then(|mut g| g.take());
    if let Some(tx) = sender {
        let _ = tx.send(allow);
    }
}

/// Runs the screen-control self-check and returns one line per requirement.
#[tauri::command]
pub async fn diagnose_screen_control(app: AppHandle) -> Vec<DiagItem> {
    crate::agent::diagnose(&app).await
}
