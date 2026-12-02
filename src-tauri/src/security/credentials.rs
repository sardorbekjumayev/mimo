use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Serializes read-modify-write cycles on the secrets file.
static WRITE_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Default, Serialize, Deserialize)]
struct SecretsFile {
    uzbekvoice_api_key: Option<String>,
    groq_api_key: Option<String>,
}

/// Which provider an API key belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    Groq,
    UzbekVoice,
}

impl KeyKind {
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_lowercase().as_str() {
            "groq" => Ok(Self::Groq),
            "uzbekvoice" | "voice" => Ok(Self::UzbekVoice),
            other => Err(format!("Noma'lum kalit turi: {other}")),
        }
    }

    fn env_var(self) -> &'static str {
        match self {
            Self::Groq => "GROQ_API_KEY",
            Self::UzbekVoice => "UZBEKVOICE_API_KEY",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Groq => "Groq",
            Self::UzbekVoice => "UzbekVoice",
        }
    }

    fn slot(self, data: &mut SecretsFile) -> &mut Option<String> {
        match self {
            Self::Groq => &mut data.groq_api_key,
            Self::UzbekVoice => &mut data.uzbekvoice_api_key,
        }
    }

    fn read(self, data: &SecretsFile) -> Option<String> {
        match self {
            Self::Groq => data.groq_api_key.clone(),
            Self::UzbekVoice => data.uzbekvoice_api_key.clone(),
        }
    }
}

/// Where a resolved key was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeySource {
    /// Saved from the Mimo Settings panel.
    Settings,
    /// Process environment variable.
    Environment,
    /// `.env` file next to the working directory.
    DotEnv,
}

impl KeySource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Settings => "settings",
            Self::Environment => "env",
            Self::DotEnv => "dotenv",
        }
    }
}

pub struct ResolvedKey {
    pub value: String,
    pub source: KeySource,
}

pub(crate) fn config_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("mimo"))
}

fn secrets_file_path() -> Option<PathBuf> {
    Some(config_dir()?.join("secrets.json"))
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

    // Write to a sibling temp file with 0600 from the start, then atomically rename,
    // so the key is never world-readable and a crash cannot leave a half-written file.
    let tmp = path.with_extension("json.tmp");
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&tmp)
            .map_err(|e| e.to_string())?;
        f.write_all(json.as_bytes()).map_err(|e| e.to_string())?;
    }
    #[cfg(not(unix))]
    fs::write(&tmp, json).map_err(|e| e.to_string())?;

    fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

/// Resolves a key. Keys saved from Settings win over the environment, so that
/// updating a key in the UI always takes effect immediately (no restart needed).
pub fn resolve_key(kind: KeyKind) -> Option<ResolvedKey> {
    let non_empty = |s: String| {
        let t = s.trim().to_string();
        (!t.is_empty()).then_some(t)
    };

    if let Some(value) = kind.read(&read_secrets_file()).and_then(non_empty) {
        return Some(ResolvedKey {
            value,
            source: KeySource::Settings,
        });
    }
    if let Some(value) = std::env::var(kind.env_var()).ok().and_then(non_empty) {
        return Some(ResolvedKey {
            value,
            source: KeySource::Environment,
        });
    }
    for candidate in [Path::new(".env"), Path::new("../.env")] {
        if let Some(value) = read_dotenv_key(candidate, kind.env_var()) {
            return Some(ResolvedKey {
                value,
                source: KeySource::DotEnv,
            });
        }
    }
    None
}

pub fn load_uzbekvoice_api_key() -> Option<String> {
    resolve_key(KeyKind::UzbekVoice).map(|k| k.value)
}

pub fn load_groq_api_key() -> Option<String> {
    resolve_key(KeyKind::Groq).map(|k| k.value)
}

pub fn has_uzbekvoice_api_key() -> bool {
    load_uzbekvoice_api_key().is_some()
}

pub fn has_groq_api_key() -> bool {
    load_groq_api_key().is_some()
}

/// Shortened form that is safe to show in the UI (never the full key).
pub fn mask_key(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    if chars.len() <= 10 {
        return "••••••".to_string();
    }
    let head: String = chars[..4].iter().collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{head}…{tail}")
}

/// Cleans up what users typically paste: surrounding spaces/quotes and a "Bearer " prefix.
fn sanitize_key(raw: &str) -> Result<String, String> {
    let mut key = raw.trim().trim_matches('"').trim_matches('\'').trim();
    if let Some(rest) = key.strip_prefix("Bearer ") {
        key = rest.trim();
    }
    if key.is_empty() {
        return Err("API kaliti bo'sh bo'lishi mumkin emas".to_string());
    }
    if key.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("API kaliti bo'sh joy yoki maxsus belgi saqlamasligi kerak".to_string());
    }
    if key.len() > 512 {
        return Err("API kaliti juda uzun".to_string());
    }
    Ok(key.to_string())
}

pub fn save_api_key(kind: KeyKind, api_key: &str) -> Result<(), String> {
    let key = sanitize_key(api_key).map_err(|e| format!("{}: {e}", kind.label()))?;
    let _guard = WRITE_LOCK.lock().map_err(|_| "Ichki xato".to_string())?;
    let mut data = read_secrets_file();
    *kind.slot(&mut data) = Some(key);
    write_secrets_file(&data)
}

/// Removes the key saved from Settings (environment/.env keys are left untouched).
pub fn clear_api_key(kind: KeyKind) -> Result<(), String> {
    let _guard = WRITE_LOCK.lock().map_err(|_| "Ichki xato".to_string())?;
    let mut data = read_secrets_file();
    *kind.slot(&mut data) = None;
    write_secrets_file(&data)
}

/// Returns the key exactly as `save_api_key` would store it, for pre-save verification.
pub fn clean_key(api_key: &str) -> Result<String, String> {
    sanitize_key(api_key)
}
