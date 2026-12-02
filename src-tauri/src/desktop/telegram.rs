use crate::desktop::input::{
    set_clipboard_text, VirtualKeyboard, KEY_ENTER, KEY_F, KEY_LEFTCTRL, KEY_V,
};
use crate::voice::intent::{normalize_text, url_encode};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;
use tauri::AppHandle;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContactEntry {
    pub name: String,
    pub username: Option<String>,
    pub phone: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingTelegram {
    pub recipient: String,
    pub resolved_name: Option<String>,
    pub resolved_username: Option<String>,
    pub resolved_phone: Option<String>,
    pub message: String,
}

fn contacts_file_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("mimo").join("contacts.json"))
}

pub fn load_contacts() -> Vec<ContactEntry> {
    let Some(path) = contacts_file_path() else {
        return Vec::new();
    };
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<Vec<ContactEntry>>(&raw).ok())
        .unwrap_or_default()
}

pub fn save_contact(entry: ContactEntry) -> Result<Vec<ContactEntry>, String> {
    let clean_name = entry.name.trim().to_string();
    if clean_name.is_empty() {
        return Err("Kontakt ismi bo'sh bo'lmasin".to_string());
    }
    let clean_user = entry
        .username
        .map(|u| u.trim().trim_start_matches('@').to_string())
        .filter(|u| !u.is_empty());
    let clean_phone = entry
        .phone
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty());

    if clean_user.is_none() && clean_phone.is_none() {
        return Err("Username yoki telefon raqamidan birini kiriting".to_string());
    }

    let mut contacts = load_contacts();
    let key = normalize_text(&clean_name);
    contacts.retain(|c| normalize_text(&c.name) != key);
    contacts.push(ContactEntry {
        name: clean_name,
        username: clean_user,
        phone: clean_phone,
    });
    persist_contacts(&contacts)?;
    Ok(contacts)
}

pub fn delete_contact(name: &str) -> Result<Vec<ContactEntry>, String> {
    let key = normalize_text(name);
    let mut contacts = load_contacts();
    contacts.retain(|c| normalize_text(&c.name) != key);
    persist_contacts(&contacts)?;
    Ok(contacts)
}

fn persist_contacts(contacts: &[ContactEntry]) -> Result<(), String> {
    let path = contacts_file_path()
        .ok_or_else(|| "Konfiguratsiya papkasi topilmadi".to_string())?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(contacts).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| e.to_string())
}

fn strip_uzbek_dative(word: &str) -> &str {
    for suffix in ["joniga", "jonga", "ga", "ka", "qa", "ni"] {
        if word.len() > suffix.len() + 2 && word.ends_with(suffix) {
            return &word[..word.len() - suffix.len()];
        }
    }
    word
}

pub fn resolve_recipient(recipient: &str) -> PendingTelegramCandidate {
    let trimmed = recipient.trim();
    if let Some(handle) = trimmed.strip_prefix('@') {
        let clean = handle.trim().to_string();
        if !clean.is_empty() {
            return PendingTelegramCandidate {
                resolved_name: Some(clean.clone()),
                resolved_username: Some(clean),
                resolved_phone: None,
            };
        }
    }

    let norm = normalize_text(trimmed);
    let stem = strip_uzbek_dative(&norm);
    let contacts = load_contacts();

    for c in &contacts {
        let cname = normalize_text(&c.name);
        if cname == norm || cname == stem || cname.contains(stem) || stem.contains(&cname) {
            return PendingTelegramCandidate {
                resolved_name: Some(c.name.clone()),
                resolved_username: c.username.clone(),
                resolved_phone: c.phone.clone(),
            };
        }
        if let Some(u) = &c.username {
            if u.eq_ignore_ascii_case(trimmed) || u.eq_ignore_ascii_case(stem) {
                return PendingTelegramCandidate {
                    resolved_name: Some(c.name.clone()),
                    resolved_username: Some(u.clone()),
                    resolved_phone: c.phone.clone(),
                };
            }
        }
    }

    PendingTelegramCandidate {
        resolved_name: None,
        resolved_username: None,
        resolved_phone: None,
    }
}

pub struct PendingTelegramCandidate {
    pub resolved_name: Option<String>,
    pub resolved_username: Option<String>,
    pub resolved_phone: Option<String>,
}

/// Opens the target Telegram chat via `tg://resolve` (or searches in Telegram Desktop) and sends the message.
pub async fn dispatch_telegram_message(
    app: &AppHandle,
    recipient: &str,
    username_override: Option<&str>,
    phone_override: Option<&str>,
    message: &str,
) -> Result<String, String> {
    let resolved = resolve_recipient(recipient);
    let username = username_override
        .map(|s| s.trim().trim_start_matches('@').to_string())
        .filter(|s| !s.is_empty())
        .or(resolved.resolved_username);
    let phone = phone_override
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or(resolved.resolved_phone);

    let encoded_msg = url_encode(message);

    if let Some(user) = username {
        let tg_uri = format!("tg://resolve?domain={user}&text={encoded_msg}");
        open_tg_uri(&tg_uri)?;
        tokio::time::sleep(Duration::from_millis(950)).await;
        tokio::task::spawn_blocking(|| {
            let mut kb = VirtualKeyboard::create()?;
            kb.tap_key(KEY_ENTER)
        })
        .await
        .map_err(|e| e.to_string())??;
        return Ok(format!("@{user} ga Telegram xabari yuborildi"));
    }

    if let Some(ph) = phone {
        let digits: String = ph.chars().filter(|c| c.is_ascii_digit() || *c == '+').collect();
        let tg_uri = format!("tg://resolve?phone={}&text={encoded_msg}", url_encode(&digits));
        open_tg_uri(&tg_uri)?;
        tokio::time::sleep(Duration::from_millis(950)).await;
        tokio::task::spawn_blocking(|| {
            let mut kb = VirtualKeyboard::create()?;
            kb.tap_key(KEY_ENTER)
        })
        .await
        .map_err(|e| e.to_string())??;
        return Ok(format!("{ph} ga Telegram xabari yuborildi"));
    }

    // Contact not saved yet: bring up Telegram Desktop, search the recipient, and copy message to clipboard.
    launch_or_focus_telegram()?;
    tokio::time::sleep(Duration::from_millis(750)).await;

    let search_name = strip_uzbek_dative(&normalize_text(recipient)).to_string();
    set_clipboard_text(app, &search_name).await?;
    tokio::task::spawn_blocking(|| {
        let mut kb = VirtualKeyboard::create()?;
        kb.send_combo(&[KEY_LEFTCTRL], KEY_F)?;
        std::thread::sleep(Duration::from_millis(140));
        kb.send_combo(&[KEY_LEFTCTRL], KEY_V)?;
        Ok::<(), String>(())
    })
    .await
    .map_err(|e| e.to_string())??;

    tokio::time::sleep(Duration::from_millis(120)).await;
    set_clipboard_text(app, message).await?;

    Ok(format!(
        "Telegramda \"{search_name}\" qidirildi va xabar buferga nusxalandi (chatni tanlab Ctrl+V bosing)"
    ))
}

fn open_tg_uri(uri: &str) -> Result<(), String> {
    Command::new("xdg-open")
        .arg(uri)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Telegram havolasini ochib bo'lmadi: {e}"))?;
    Ok(())
}

fn launch_or_focus_telegram() -> Result<(), String> {
    for bin in ["telegram-desktop", "/snap/bin/telegram-desktop", "Telegram"] {
        if Command::new(bin)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
        {
            return Ok(());
        }
    }
    Err("Telegram Desktop topilmadi".to_string())
}
