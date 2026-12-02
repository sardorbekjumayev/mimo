use crate::ai::groq::{BrainPlan, GroqClient, GROQ_AUTH_ERROR};
use crate::commands::window_commands::set_menu_expanded_internal;
use crate::core::app_state::{AppState, CharacterState};
use crate::desktop::input::{paste_text_at_cursor, perform_browser_tab_action};
use crate::desktop::telegram::{
    dispatch_telegram_message, load_contacts, resolve_recipient, PendingTelegram,
};
use crate::security::credentials::{load_groq_api_key, load_uzbekvoice_api_key};
use crate::voice::audio::{
    bytes_to_i16_le, compute_rms, pcm16_to_wav, play_wav_bytes, spawn_mic_stream, CHUNK_BYTES,
    CHUNK_SAMPLES, SAMPLE_RATE, VAD_RMS_THRESHOLD,
};
use crate::voice::intent::{
    execute_intent, normalize_text, open_url_xdg, parse_intent, read_battery_percent,
    run_date_cmd, spawn_detached, strip_wake_word, ActionOutcome,
};
use crate::voice::uzbekvoice::UzbekVoiceClient;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::AsyncReadExt;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceStatusEvent {
    pub phase: String, // "idle" | "listening" | "thinking" | "speaking" | "error"
    pub hands_free: bool,
    pub dictation_mode: bool,
    pub heard: Option<String>,
    pub reply: Option<String>,
    pub character_state: CharacterState,
}

pub struct VoiceRuntime {
    pub client: UzbekVoiceClient,
    pub groq: GroqClient,
    pub hands_free_running: Arc<AtomicBool>,
    pub dictation_mode: Arc<AtomicBool>,
    pub busy: Arc<AtomicBool>,
    pub pending_telegram: Mutex<Option<PendingTelegram>>,
    /// True while the screen-control agent is carrying out a task.
    pub agent_running: Arc<AtomicBool>,
    /// Set to ask the running agent to stop at its next checkpoint.
    pub agent_cancel: Arc<AtomicBool>,
    /// Pending "is this risky step OK?" answer channel of the running agent.
    pub pending_agent: Mutex<Option<tokio::sync::oneshot::Sender<bool>>>,
}

impl Default for VoiceRuntime {
    fn default() -> Self {
        Self {
            client: UzbekVoiceClient::new(),
            groq: GroqClient::new(),
            hands_free_running: Arc::new(AtomicBool::new(false)),
            dictation_mode: Arc::new(AtomicBool::new(false)),
            busy: Arc::new(AtomicBool::new(false)),
            pending_telegram: Mutex::new(None),
            agent_running: Arc::new(AtomicBool::new(false)),
            agent_cancel: Arc::new(AtomicBool::new(false)),
            pending_agent: Mutex::new(None),
        }
    }
}

pub fn emit_voice_status(
    app: &AppHandle,
    phase: &str,
    heard: Option<String>,
    reply: Option<String>,
    char_state: CharacterState,
) {
    if let Ok(mut guard) = app.state::<AppState>().inner.lock() {
        guard.character_state = char_state;
    }
    let rt = app.state::<VoiceRuntime>();
    let _ = app.emit(
        "voice://status",
        VoiceStatusEvent {
            phase: phase.to_string(),
            hands_free: rt.hands_free_running.load(Ordering::Relaxed),
            dictation_mode: rt.dictation_mode.load(Ordering::Relaxed),
            heard,
            reply,
            character_state: char_state,
        },
    );
}

pub fn current_fallback_char_state(app: &AppHandle) -> CharacterState {
    if app
        .state::<AppState>()
        .inner
        .lock()
        .map(|g| g.menu_open)
        .unwrap_or(false)
    {
        CharacterState::Active
    } else {
        CharacterState::Idle
    }
}

fn is_stop_dictation_phrase(norm: &str) -> bool {
    [
        "diktovkani o'chir",
        "diktovkani to'xtat",
        "yozishni to'xtat",
        "yozib borishni to'xtat",
        "stop dictation",
    ]
    .iter()
    .any(|p| norm.contains(p))
}

fn is_stop_agent_phrase(norm: &str) -> bool {
    matches!(
        norm,
        "to'xta" | "toxta" | "to'xtat" | "toxtat" | "stop" | "bas" | "bekor qil" | "bekor"
    )
}

fn is_confirm_phrase(norm: &str) -> bool {
    matches!(
        norm,
        "ha" | "ha yubor"
            | "yubor"
            | "jo'nat"
            | "jonat"
            | "mayli"
            | "bo'pti"
            | "bopti"
            | "tasdiqlayman"
            | "yes"
            | "send"
    )
}

fn is_cancel_phrase(norm: &str) -> bool {
    matches!(
        norm,
        "yo'q" | "yoq" | "bekor qil" | "bekor" | "yuborma" | "kerak emas" | "no" | "cancel"
    )
}

/// Analyzes and executes a user command using Groq AI (with deterministic fallback).
pub async fn handle_user_command(
    app: &AppHandle,
    raw_text: &str,
    speak_reply: bool,
    tts_model: &str,
) -> ActionOutcome {
    let rt = app.state::<VoiceRuntime>();
    let norm = normalize_text(raw_text);

    // 0. A screen task is running: a spoken/typed "stop" cancels it.
    if rt.agent_running.load(Ordering::Relaxed) {
        if is_stop_agent_phrase(&norm) {
            rt.agent_cancel.store(true, Ordering::SeqCst);
            if let Ok(mut g) = rt.pending_agent.lock() {
                *g = None;
            }
            return ActionOutcome {
                reply: "To'xtatyapman".to_string(),
                open_menu: false,
                close_menu: false,
                succeeded: true,
            };
        }
        return ActionOutcome {
            reply: "Hozir boshqa vazifani bajaryapman. To'xtatish uchun \"to'xta\" deng.".to_string(),
            open_menu: false,
            close_menu: false,
            succeeded: false,
        };
    }

    // 1. Continuous Dictation Mode: type spoken words straight to cursor.
    if rt.dictation_mode.load(Ordering::Relaxed) {
        if is_stop_dictation_phrase(&norm) {
            rt.dictation_mode.store(false, Ordering::SeqCst);
            let outcome = ActionOutcome {
                reply: "Yozib borish to'xtatildi".to_string(),
                open_menu: false,
                close_menu: false,
                succeeded: true,
            };
            speak_if_requested(app, &outcome.reply, speak_reply, tts_model).await;
            return outcome;
        }

        let to_type = format!("{} ", raw_text.trim());
        let outcome = match paste_text_at_cursor(app, &to_type, false).await {
            Ok(()) => ActionOutcome {
                reply: format!("Yozildi: {}", raw_text.trim()),
                open_menu: false,
                close_menu: false,
                succeeded: true,
            },
            Err(err) => ActionOutcome {
                reply: err,
                open_menu: false,
                close_menu: false,
                succeeded: false,
            },
        };
        return outcome;
    }

    // 2. Pending Telegram confirmation flow (voice "Ha, yubor" / "Yo'q").
    let pending = rt
        .pending_telegram
        .lock()
        .ok()
        .and_then(|g| g.clone());
    if let Some(p) = pending {
        if is_confirm_phrase(&norm) {
            if let Ok(mut g) = rt.pending_telegram.lock() {
                *g = None;
            }
            let _ = app.emit("telegram://confirm", Option::<PendingTelegram>::None);
            let res = dispatch_telegram_message(
                app,
                &p.recipient,
                p.resolved_username.as_deref(),
                p.resolved_phone.as_deref(),
                &p.message,
            )
            .await;
            let outcome = match res {
                Ok(msg) => ActionOutcome {
                    reply: msg,
                    open_menu: false,
                    close_menu: false,
                    succeeded: true,
                },
                Err(err) => ActionOutcome {
                    reply: err,
                    open_menu: false,
                    close_menu: false,
                    succeeded: false,
                },
            };
            speak_if_requested(app, &outcome.reply, speak_reply, tts_model).await;
            return outcome;
        } else if is_cancel_phrase(&norm) {
            if let Ok(mut g) = rt.pending_telegram.lock() {
                *g = None;
            }
            let _ = app.emit("telegram://confirm", Option::<PendingTelegram>::None);
            let outcome = ActionOutcome {
                reply: "Telegram xabari bekor qilindi".to_string(),
                open_menu: false,
                close_menu: false,
                succeeded: true,
            };
            speak_if_requested(app, &outcome.reply, speak_reply, tts_model).await;
            return outcome;
        }
    }

    // 3. Groq AI brain analysis (if configured), otherwise fallback parser.
    let outcome = if let Some(groq_key) = load_groq_api_key() {
        let contacts = load_contacts();
        let groq = rt.groq.clone();
        match groq.analyze_command(&groq_key, raw_text, &contacts).await {
            Ok(plan) => {
                eprintln!("[mimo] buyruq: '{raw_text}' -> reja: {plan:?}");
                execute_brain_plan(app, plan, tts_model).await
            }
            // Bad key: tell the user where to fix it instead of silently degrading.
            Err(err) if err == GROQ_AUTH_ERROR => ActionOutcome {
                reply: format!("{GROQ_AUTH_ERROR}. Sozlamalar bo'limida yangilang."),
                open_menu: true,
                close_menu: false,
                succeeded: false,
            },
            Err(err) => {
                eprintln!("[mimo] Groq rejasi olinmadi ({err}); oddiy parser ishlatiladi");
                execute_intent(parse_intent(raw_text))
            }
        }
    } else {
        execute_intent(parse_intent(raw_text))
    };

    if outcome.open_menu {
        if let Some(win) = app.get_webview_window("main") {
            let _ = set_menu_expanded_internal(&win, &app.state::<AppState>(), true);
        }
    } else if outcome.close_menu {
        if let Some(win) = app.get_webview_window("main") {
            let _ = set_menu_expanded_internal(&win, &app.state::<AppState>(), false);
        }
    }

    emit_voice_status(
        app,
        "speaking",
        Some(raw_text.to_string()),
        Some(outcome.reply.clone()),
        if outcome.succeeded {
            CharacterState::Happy
        } else {
            CharacterState::Active
        },
    );

    speak_if_requested(app, &outcome.reply, speak_reply, tts_model).await;

    emit_voice_status(
        app,
        "idle",
        Some(raw_text.to_string()),
        Some(outcome.reply.clone()),
        current_fallback_char_state(app),
    );

    outcome
}

pub async fn speak_if_requested(app: &AppHandle, text: &str, speak_reply: bool, tts_model: &str) {
    if !speak_reply || text.trim().is_empty() {
        return;
    }
    if let Some(api_key) = load_uzbekvoice_api_key() {
        let client = app.state::<VoiceRuntime>().client.clone();
        if let Ok(wav) = client.text_to_speech(&api_key, text, tts_model).await {
            let _ = play_wav_bytes(&wav).await;
        }
    }
}

/// Launches one of the well-known desktop apps by short name. Returns whether a launcher started.
pub fn launch_known_app(target: &str) -> bool {
    match target {
        "terminal" => ["gnome-terminal", "x-terminal-emulator", "kgx"]
            .iter()
            .any(|b| spawn_detached(b, &[]).is_ok()),
        "calculator" => ["gnome-calculator", "galculator"]
            .iter()
            .any(|b| spawn_detached(b, &[]).is_ok()),
        "files" => {
            let home = std::env::var("HOME").unwrap_or_else(|_| "/home".to_string());
            spawn_detached("xdg-open", &[home]).is_ok()
        }
        "settings" => spawn_detached("gnome-control-center", &[]).is_ok(),
        "browser" => open_url_xdg("https://www.google.com").is_ok(),
        "telegram" => ["telegram-desktop", "/snap/bin/telegram-desktop", "Telegram"]
            .iter()
            .any(|b| spawn_detached(b, &[]).is_ok()),
        "vscode" => spawn_detached("code", &[]).is_ok(),
        _ => false,
    }
}

async fn execute_brain_plan(app: &AppHandle, plan: BrainPlan, tts_model: &str) -> ActionOutcome {
    let rt = app.state::<VoiceRuntime>();
    match plan {
        BrainPlan::OpenUrl { url, reply } => match open_url_xdg(&url) {
            Ok(()) => ActionOutcome {
                reply: if reply.is_empty() {
                    "Sahifa ochilmoqda".to_string()
                } else {
                    reply
                },
                open_menu: false,
                close_menu: false,
                succeeded: true,
            },
            Err(err) => ActionOutcome {
                reply: err,
                open_menu: false,
                close_menu: false,
                succeeded: false,
            },
        },
        BrainPlan::LaunchApp { app: target, reply } => {
            let ok = launch_known_app(&target);
            ActionOutcome {
                reply: if ok {
                    if reply.is_empty() {
                        format!("{target} ochilmoqda")
                    } else {
                        reply
                    }
                } else {
                    format!("{target} ilovasini ochib bo'lmadi")
                },
                open_menu: false,
                close_menu: false,
                succeeded: ok,
            }
        }
        BrainPlan::BrowserTab {
            tab_action,
            query_or_url,
            reply,
        } => match perform_browser_tab_action(app, &tab_action, &query_or_url).await {
            Ok(msg) => ActionOutcome {
                reply: if reply.is_empty() { msg } else { reply },
                open_menu: false,
                close_menu: false,
                succeeded: true,
            },
            Err(err) => ActionOutcome {
                reply: err,
                open_menu: false,
                close_menu: false,
                succeeded: false,
            },
        },
        BrainPlan::TypeAtCursor {
            text,
            press_enter,
            reply,
        } => match paste_text_at_cursor(app, &text, press_enter).await {
            Ok(()) => ActionOutcome {
                reply: if reply.is_empty() {
                    format!("Yozildi: {text}")
                } else {
                    reply
                },
                open_menu: false,
                close_menu: false,
                succeeded: true,
            },
            Err(err) => ActionOutcome {
                reply: err,
                open_menu: false,
                close_menu: false,
                succeeded: false,
            },
        },
        BrainPlan::DictationMode { enabled, reply } => {
            rt.dictation_mode.store(enabled, Ordering::SeqCst);
            if enabled && !rt.hands_free_running.load(Ordering::Relaxed) {
                let _ = start_hands_free_listener(app.clone(), "sevinch".to_string());
            }
            ActionOutcome {
                reply: if reply.is_empty() {
                    if enabled {
                        "Yozib borish yoqildi. Kursor qo'yib gapiravering.".to_string()
                    } else {
                        "Yozib borish o'chirildi.".to_string()
                    }
                } else {
                    reply
                },
                open_menu: false,
                close_menu: false,
                succeeded: true,
            }
        }
        BrainPlan::TelegramSend {
            recipient,
            message,
            auto_send,
            reply,
        } => {
            let candidate = resolve_recipient(&recipient);
            let has_target =
                candidate.resolved_username.is_some() || candidate.resolved_phone.is_some();

            if auto_send && has_target {
                match dispatch_telegram_message(
                    app,
                    &recipient,
                    candidate.resolved_username.as_deref(),
                    candidate.resolved_phone.as_deref(),
                    &message,
                )
                .await
                {
                    Ok(msg) => ActionOutcome {
                        reply: msg,
                        open_menu: false,
                        close_menu: false,
                        succeeded: true,
                    },
                    Err(err) => ActionOutcome {
                        reply: err,
                        open_menu: false,
                        close_menu: false,
                        succeeded: false,
                    },
                }
            } else {
                let pending = PendingTelegram {
                    recipient: recipient.clone(),
                    resolved_name: candidate.resolved_name,
                    resolved_username: candidate.resolved_username,
                    resolved_phone: candidate.resolved_phone,
                    message: message.clone(),
                };
                if let Ok(mut g) = rt.pending_telegram.lock() {
                    *g = Some(pending.clone());
                }
                let _ = app.emit("telegram://confirm", Some(pending));
                ActionOutcome {
                    reply: if reply.is_empty() {
                        format!("{recipient} ga \"{message}\" deb yuboraymi?")
                    } else {
                        reply
                    },
                    open_menu: true,
                    close_menu: false,
                    succeeded: true,
                }
            }
        }
        BrainPlan::SystemInfo { kind, .. } => {
            let reply = match kind.as_str() {
                "time" => format!(
                    "Hozir soat {}",
                    run_date_cmd("+%H:%M").unwrap_or_else(|| "aniqlanmadi".to_string())
                ),
                "date" => format!(
                    "Bugungi sana {}",
                    run_date_cmd("+%d.%m.%Y").unwrap_or_else(|| "aniqlanmadi".to_string())
                ),
                "battery" => read_battery_percent()
                    .map(|p| format!("Batareya quvvati {p} foiz"))
                    .unwrap_or_else(|| "Batareya ma'lumoti topilmadi".to_string()),
                _ => "Ma'lumot topilmadi".to_string(),
            };
            ActionOutcome {
                reply,
                open_menu: false,
                close_menu: false,
                succeeded: true,
            }
        }
        BrainPlan::UiControl { command, reply } => match command.as_str() {
            "open_menu" => ActionOutcome {
                reply: if reply.is_empty() {
                    "Mana menyu".to_string()
                } else {
                    reply
                },
                open_menu: true,
                close_menu: false,
                succeeded: true,
            },
            "close_menu" => ActionOutcome {
                reply: if reply.is_empty() {
                    "Xo'p, shu yerdaman".to_string()
                } else {
                    reply
                },
                open_menu: false,
                close_menu: true,
                succeeded: true,
            },
            "exit" => {
                app.exit(0);
                ActionOutcome {
                    reply: "Xayr!".to_string(),
                    open_menu: false,
                    close_menu: false,
                    succeeded: true,
                }
            }
            _ => ActionOutcome {
                reply,
                open_menu: false,
                close_menu: false,
                succeeded: true,
            },
        },
        BrainPlan::ScreenTask { goal, .. } => {
            crate::agent::run_screen_task(app, &goal, tts_model).await
        }
        BrainPlan::Speak { reply } => ActionOutcome {
            reply,
            open_menu: false,
            close_menu: false,
            succeeded: true,
        },
    }
}

/// Processes a single captured WAV utterance: STT -> Wake/Groq/Intent -> Action -> TTS playback.
pub async fn process_utterance(
    app: &AppHandle,
    wav_bytes: Vec<u8>,
    require_wake_word: bool,
    tts_model: &str,
) -> Result<(String, ActionOutcome), String> {
    let api_key = load_uzbekvoice_api_key()
        .ok_or_else(|| "UZBEKVOICE_API_KEY topilmadi".to_string())?;
    let runtime = app.state::<VoiceRuntime>();
    let client = runtime.client.clone();
    let in_dictation = runtime.dictation_mode.load(Ordering::Relaxed);

    emit_voice_status(app, "thinking", None, None, CharacterState::Thinking);
    let heard = client.speech_to_text(&api_key, wav_bytes).await?;

    if heard.trim().is_empty() {
        emit_voice_status(app, "idle", None, None, current_fallback_char_state(app));
        return Err("Nutq aniqlanmadi".to_string());
    }

    if in_dictation {
        let outcome = handle_user_command(app, &heard, false, tts_model).await;
        emit_voice_status(
            app,
            "idle",
            Some(heard.clone()),
            Some(outcome.reply.clone()),
            current_fallback_char_state(app),
        );
        return Ok((heard, outcome));
    }

    let (woke, command_part) = strip_wake_word(&heard);
    if require_wake_word && !woke {
        emit_voice_status(app, "idle", Some(heard), None, CharacterState::Idle);
        return Ok((
            String::new(),
            ActionOutcome {
                reply: String::new(),
                open_menu: false,
                close_menu: false,
                succeeded: false,
            },
        ));
    }

    if woke && command_part.is_empty() {
        if let Some(win) = app.get_webview_window("main") {
            let _ = set_menu_expanded_internal(&win, &app.state::<AppState>(), true);
        }
        let reply = "Labbay! Eshitaman.".to_string();
        emit_voice_status(
            app,
            "speaking",
            Some(heard.clone()),
            Some(reply.clone()),
            CharacterState::Happy,
        );
        speak_if_requested(app, &reply, true, tts_model).await;
        emit_voice_status(
            app,
            "idle",
            Some(heard.clone()),
            Some(reply.clone()),
            current_fallback_char_state(app),
        );
        return Ok((
            heard,
            ActionOutcome {
                reply,
                open_menu: true,
                close_menu: false,
                succeeded: true,
            },
        ));
    }

    let text_to_analyze = if woke { &command_part } else { &heard };
    let outcome = handle_user_command(app, text_to_analyze, true, tts_model).await;
    Ok((heard, outcome))
}

/// Starts the low-CPU local VAD listener loop for "Hi, Mimo!" wake-word and dictation.
pub fn start_hands_free_listener(app: AppHandle, tts_model: String) -> Result<(), String> {
    if load_uzbekvoice_api_key().is_none() {
        return Err("UZBEKVOICE_API_KEY sozlanmagan".to_string());
    }

    let runtime = app.state::<VoiceRuntime>();
    if runtime
        .hands_free_running
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Ok(());
    }

    let running = runtime.hands_free_running.clone();
    let busy = runtime.busy.clone();
    let dictation_flag = runtime.dictation_mode.clone();

    emit_voice_status(
        &app,
        "idle",
        None,
        Some("Tinglash yoqildi (\"Hi, Mimo!\" deng)".to_string()),
        current_fallback_char_state(&app),
    );

    tauri::async_runtime::spawn(async move {
        let mut child = match spawn_mic_stream() {
            Ok(c) => c,
            Err(err) => {
                running.store(false, Ordering::SeqCst);
                emit_voice_status(&app, "error", None, Some(err), CharacterState::Error);
                return;
            }
        };

        let Some(mut stdout) = child.stdout.take() else {
            running.store(false, Ordering::SeqCst);
            emit_voice_status(
                &app,
                "error",
                None,
                Some("Mikrofon oqimi ochilmadi".to_string()),
                CharacterState::Error,
            );
            return;
        };

        let mut buf = vec![0u8; CHUNK_BYTES];
        let mut chunk_samples = Vec::with_capacity(CHUNK_SAMPLES);
        let mut pre_roll: Vec<i16> = Vec::with_capacity(CHUNK_SAMPLES * 4);
        let mut recorded: Vec<i16> = Vec::new();
        let mut speech_started = false;
        let mut silence_chunks = 0usize;
        let mut active_window_until: Option<Instant> = None;

        while running.load(Ordering::Relaxed) {
            if stdout.read_exact(&mut buf).await.is_err() {
                break;
            }

            if busy.load(Ordering::Relaxed) {
                speech_started = false;
                recorded.clear();
                pre_roll.clear();
                continue;
            }

            bytes_to_i16_le(&buf, &mut chunk_samples);
            let rms = compute_rms(&chunk_samples);

            if !speech_started {
                if pre_roll.len() >= CHUNK_SAMPLES * 3 {
                    pre_roll.drain(0..CHUNK_SAMPLES);
                }
                pre_roll.extend_from_slice(&chunk_samples);

                if rms >= VAD_RMS_THRESHOLD {
                    speech_started = true;
                    recorded.clear();
                    recorded.extend_from_slice(&pre_roll);
                    silence_chunks = 0;
                    emit_voice_status(&app, "listening", None, None, CharacterState::Listening);
                }
            } else {
                recorded.extend_from_slice(&chunk_samples);
                let max_samples = SAMPLE_RATE as usize * 8;
                if rms < VAD_RMS_THRESHOLD {
                    silence_chunks += 1;
                } else {
                    silence_chunks = 0;
                }

                if silence_chunks >= 8 || recorded.len() >= max_samples {
                    speech_started = false;
                    let captured = std::mem::take(&mut recorded);
                    pre_roll.clear();

                    if captured.len() < SAMPLE_RATE as usize / 3 {
                        emit_voice_status(&app, "idle", None, None, current_fallback_char_state(&app));
                        continue;
                    }

                    let menu_open = app
                        .state::<AppState>()
                        .inner
                        .lock()
                        .map(|g| g.menu_open)
                        .unwrap_or(false);
                    let in_followup = active_window_until
                        .map(|deadline| Instant::now() < deadline)
                        .unwrap_or(false);
                    let has_pending_tg = app
                        .state::<VoiceRuntime>()
                        .pending_telegram
                        .lock()
                        .map(|g| g.is_some())
                        .unwrap_or(false);
                    let require_wake =
                        !menu_open && !in_followup && !has_pending_tg && !dictation_flag.load(Ordering::Relaxed);

                    let wav = pcm16_to_wav(&captured, SAMPLE_RATE);
                    busy.store(true, Ordering::SeqCst);
                    let result = process_utterance(&app, wav, require_wake, &tts_model).await;
                    busy.store(false, Ordering::SeqCst);

                    if let Ok((heard, outcome)) = result {
                        if !heard.is_empty() && (!require_wake || outcome.succeeded || outcome.open_menu) {
                            active_window_until = Some(Instant::now() + Duration::from_secs(16));
                        }
                    }
                }
            }
        }

        let _ = child.kill().await;
        running.store(false, Ordering::SeqCst);
        emit_voice_status(&app, "idle", None, None, current_fallback_char_state(&app));
    });

    Ok(())
}

pub fn stop_hands_free_listener(app: &AppHandle) {
    let runtime = app.state::<VoiceRuntime>();
    runtime.hands_free_running.store(false, Ordering::SeqCst);
    emit_voice_status(
        app,
        "idle",
        None,
        Some("Tinglash o'chirildi".to_string()),
        current_fallback_char_state(app),
    );
}
