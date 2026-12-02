use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Serialize, Deserialize)]
struct SecretsFile {
    uzbekvoice_api_key: Option<String>,
    groq_api_key: Option<String>,
}

fn secrets_file_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("mimo").join("secrets.json"))
}

fn read_dotenv_key(path: &Path, var_name: &str) -> Option<String> {
    let content = fs::read_to_string(path).ok()?;
    let prefix = format!("{var_name}=");
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(val) = trimmed.strip_prefix(&prefix) {
            let cleaned = val.trim().trim_matches('"').trim_matches('\'');
            if !cleaned.is_empty() {
                return Some(cleaned.to_string());
            }
        }
    }
    None
}

fn read_secrets_file() -> SecretsFile {
    let Some(path) = secrets_file_path() else {
        return SecretsFile::default();
    };
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<SecretsFile>(&raw).ok())
        .unwrap_or_default()
}

fn write_secrets_file(data: &SecretsFile) -> Result<(), String> {
    let path = secrets_file_path()
        .ok_or_else(|| "Konfiguratsiya papkasi topilmadi".to_string())?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
        }
    }
    let json = serde_json::to_string_pretty(data).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn load_secret(env_var: &str, selector: impl FnOnce(&SecretsFile) -> Option<String>) -> Option<String> {
    if let Ok(val) = std::env::var(env_var) {
        let trimmed = val.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    for candidate in [Path::new(".env"), Path::new("../.env")] {
        if let Some(found) = read_dotenv_key(candidate, env_var) {
            return Some(found);
        }
    }
    selector(&read_secrets_file())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn load_uzbekvoice_api_key() -> Option<String> {
    load_secret("UZBEKVOICE_API_KEY", |s| s.uzbekvoice_api_key.clone())
}

pub fn load_groq_api_key() -> Option<String> {
    load_secret("GROQ_API_KEY", |s| s.groq_api_key.clone())
}

pub fn has_uzbekvoice_api_key() -> bool {
    load_uzbekvoice_api_key().is_some()
}

pub fn has_groq_api_key() -> bool {
    load_groq_api_key().is_some()
}

pub fn save_uzbekvoice_api_key(api_key: &str) -> Result<(), String> {
    let trimmed = api_key.trim();
    if trimmed.is_empty() {
        return Err("API kaliti bo'sh bo'lishi mumkin emas".to_string());
    }
    let mut data = read_secrets_file();
    data.uzbekvoice_api_key = Some(trimmed.to_string());
    write_secrets_file(&data)
}

pub fn save_groq_api_key(api_key: &str) -> Result<(), String> {
    let trimmed = api_key.trim();
    if trimmed.is_empty() {
        return Err("Groq API kaliti bo'sh bo'lishi mumkin emas".to_string());
    }
    let mut data = read_secrets_file();
    data.groq_api_key = Some(trimmed.to_string());
    write_secrets_file(&data)
}
