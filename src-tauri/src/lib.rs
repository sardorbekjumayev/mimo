mod agent;
mod ai;
mod commands;
mod core;
mod desktop;
mod security;
mod voice;

use commands::agent_commands::{
    answer_agent_confirm, diagnose_screen_control, get_agent_settings, set_screen_control,
    stop_agent,
};
use commands::settings_commands::{clear_saved_api_key, get_api_keys_status, save_api_key};
use commands::voice_commands::{
    cancel_telegram_send, confirm_telegram_send, delete_telegram_contact, get_telegram_contacts,
    get_voice_status, listen_and_act, run_text_command, save_telegram_contact, set_dictation_mode,
    set_hands_free_listening, speak_text,
};
use commands::window_commands::{
    exit_app, get_resource_stats, position_initial_window, save_window_position,
    set_character_state, set_menu_expanded, start_drag,
};
use core::app_state::AppState;
use tauri::{Manager, WindowEvent};
use voice::listener::VoiceRuntime;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::default())
        .manage(VoiceRuntime::default())
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                let state = app.state::<AppState>();
                position_initial_window(&window, &state);

                let win_clone = window.clone();
                window.on_window_event(move |event| {
                    if let WindowEvent::Moved(_) = event {
                        // Keep saved position current after native WM drags.
                        if let Ok(pos) = win_clone.outer_position() {
                            if let Ok(mut guard) = win_clone.state::<AppState>().inner.lock() {
                                if !guard.menu_open {
                                    guard.compact_position =
                                        Some(core::app_state::SavedPosition { x: pos.x, y: pos.y });
                                }
                            }
                        }
                    }
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            set_menu_expanded,
            start_drag,
            save_window_position,
            set_character_state,
            get_resource_stats,
            exit_app,
            get_voice_status,
            get_api_keys_status,
            save_api_key,
            clear_saved_api_key,
            get_agent_settings,
            set_screen_control,
            stop_agent,
            answer_agent_confirm,
            diagnose_screen_control,
            set_hands_free_listening,
            set_dictation_mode,
            listen_and_act,
            speak_text,
            run_text_command,
            confirm_telegram_send,
            cancel_telegram_send,
            get_telegram_contacts,
            save_telegram_contact,
            delete_telegram_contact
        ])
        .run(tauri::generate_context!())
        .expect("error while running Mimo");
}
