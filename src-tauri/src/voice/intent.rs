use std::fs;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Intent {
    WakeOnly,
    OpenUrl { url: String, reply: String },
    LaunchApp { bins: Vec<&'static str>, args: Vec<String>, fallback_url: Option<&'static str>, reply: String },
    SpeakReply { reply: String, close_menu: bool, open_menu: bool },
    Unknown { heard: String },
}

#[derive(Debug, Clone)]
pub struct ActionOutcome {
    pub reply: String,
    pub open_menu: bool,
    pub close_menu: bool,
    pub succeeded: bool,
}

/// Normalizes STT output (handles apostrophes, punctuation, and basic Cyrillic-to-Latin).
pub fn normalize_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '‘' | '’' | '`' | 'ʻ' | 'ʼ' => out.push('\''),
            'а' | 'А' => out.push('a'),
            'б' | 'Б' => out.push('b'),
            'в' | 'В' => out.push('v'),
            'г' | 'Г' => out.push('g'),
            'д' | 'Д' => out.push('d'),
            'е' | 'Е' => out.push('e'),
            'ж' | 'Ж' => out.push('j'),
            'з' | 'З' => out.push('z'),
            'и' | 'И' => out.push('i'),
            'й' | 'Й' => out.push('y'),
            'к' | 'К' => out.push('k'),
            'л' | 'Л' => out.push('l'),
            'м' | 'М' => out.push('m'),
            'н' | 'Н' => out.push('n'),
            'о' | 'О' => out.push('o'),
            'п' | 'П' => out.push('p'),
            'р' | 'Р' => out.push('r'),
            'с' | 'С' => out.push('s'),
            'т' | 'Т' => out.push('t'),
            'у' | 'У' => out.push('u'),
            'ф' | 'Ф' => out.push('f'),
            'х' | 'Х' | 'ҳ' | 'Ҳ' => out.push('h'),
            'ч' | 'Ч' => out.push_str("ch"),
            'ш' | 'Ш' => out.push_str("sh"),
            'ю' | 'Ю' => out.push_str("yu"),
            'я' | 'Я' => out.push_str("ya"),
            'қ' | 'Қ' => out.push('q'),
            'ғ' | 'Ғ' => out.push_str("g'"),
            'ў' | 'Ў' => out.push_str("o'"),
            c if c.is_alphanumeric() || c == '\'' || c.is_whitespace() => {
                for lc in c.to_lowercase() {
                    out.push(lc);
                }
            }
            _ => out.push(' '),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Checks if the utterance contains a wake phrase and returns `(matched, remaining_command)`.
pub fn strip_wake_word(raw: &str) -> (bool, String) {
    let norm = normalize_text(raw);
    if norm.is_empty() {
        return (false, String::new());
    }

    const WAKE_PREFIXES: &[&str] = &[
        "assalomu alaykum mimo",
        "hi mimo",
        "hay mimo",
        "hey mimo",
        "hello mimo",
        "salom mimo",
        "ok mimo",
        "okay mimo",
        "himimo",
        "haymimo",
        "heymimo",
        "salommimo",
        "mimo",
    ];

    for prefix in WAKE_PREFIXES {
        if norm == *prefix {
            return (true, String::new());
        }
        if let Some(rest) = norm.strip_prefix(prefix) {
            let trimmed = rest.trim();
            if rest.starts_with(' ') || trimmed.is_empty() {
                return (true, trimmed.to_string());
            }
        }
    }

    // Also match if wake word appears inside the sentence (e.g., "ey hi mimo youtube och")
    for marker in ["hi mimo", "hay mimo", "hey mimo", "salom mimo", "himimo"] {
        if let Some(idx) = norm.find(marker) {
            let after = norm[idx + marker.len()..].trim().to_string();
            return (true, after);
        }
    }

    (false, norm)
}

pub fn parse_intent(command_text: &str) -> Intent {
    let norm = normalize_text(command_text);
    if norm.is_empty() {
        return Intent::WakeOnly;
    }

    if contains_any(&norm, &["youtube", "yutub", "youtbe", "yutib"]) {
        let query = extract_search_query(
            &norm,
            &[
                "youtubeiga", "youtubega", "youtube", "yutubga", "yutubni", "yutubda",
                "yutubdan", "yutub", "youtbe", "yutib", "ga", "ni", "da", "dan", "kir",
                "kirib", "och", "ochib", "qidir", "izla", "top", "qo'y", "qoy", "ber",
            ],
        );
        if !query.is_empty() {
            return Intent::OpenUrl {
                url: format!("https://www.youtube.com/results?search_query={}", url_encode(&query)),
                reply: format!("YouTube'da {} qidirilmoqda", query),
            };
        }
        return Intent::OpenUrl {
            url: "https://www.youtube.com".to_string(),
            reply: "YouTube ochilmoqda".to_string(),
        };
    }

    if contains_any(&norm, &["google", "gugl"]) || contains_any(&norm, &["qidir", "izla"]) {
        let query = extract_search_query(
            &norm,
            &[
                "googlega", "googledan", "googleda", "google", "guglga", "gugldan",
                "gugl", "ga", "ni", "da", "dan", "kir", "och", "qidir", "qidirib",
                "izla", "top", "ber",
            ],
        );
        if !query.is_empty() {
            return Intent::OpenUrl {
                url: format!("https://www.google.com/search?q={}", url_encode(&query)),
                reply: format!("Google'da {} qidirilmoqda", query),
            };
        }
        return Intent::OpenUrl {
            url: "https://www.google.com".to_string(),
            reply: "Google ochilmoqda".to_string(),
        };
    }

    const SITE_TABLE: &[(&[&str], &str, &str)] = &[
        (&["chatgpt", "gpt"], "https://chat.openai.com", "ChatGPT ochilmoqda"),
        (&["github"], "https://github.com", "GitHub ochilmoqda"),
        (&["gmail", "pochta"], "https://mail.google.com", "Gmail ochilmoqda"),
        (&["translate", "tarjimon"], "https://translate.google.com", "Tarjimon ochilmoqda"),
    ];
    for (keys, url, reply) in SITE_TABLE {
        if contains_any(&norm, keys) {
            return Intent::OpenUrl {
                url: (*url).to_string(),
                reply: (*reply).to_string(),
            };
        }
    }

    if contains_any(&norm, &["telegram"]) {
        return Intent::LaunchApp {
            bins: vec!["telegram-desktop", "Telegram"],
            args: vec![],
            fallback_url: Some("https://web.telegram.org"),
            reply: "Telegram ochilmoqda".to_string(),
        };
    }
    if contains_any(&norm, &["terminal"]) {
        return Intent::LaunchApp {
            bins: vec!["gnome-terminal", "x-terminal-emulator", "kgx"],
            args: vec![],
            fallback_url: None,
            reply: "Terminal ochilmoqda".to_string(),
        };
    }
    if contains_any(&norm, &["kalkulyator", "calculator"]) {
        return Intent::LaunchApp {
            bins: vec!["gnome-calculator", "galculator"],
            args: vec![],
            fallback_url: None,
            reply: "Kalkulyator ochilmoqda".to_string(),
        };
    }
    if contains_any(&norm, &["fayl", "papka", "files"]) {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/home".to_string());
        return Intent::LaunchApp {
            bins: vec!["xdg-open"],
            args: vec![home],
            fallback_url: None,
            reply: "Fayllar oynasi ochilmoqda".to_string(),
        };
    }
    if contains_any(&norm, &["sozlamalar", "settings"]) {
        return Intent::LaunchApp {
            bins: vec!["gnome-control-center"],
            args: vec![],
            fallback_url: None,
            reply: "Sozlamalar ochilmoqda".to_string(),
        };
    }
    if contains_any(&norm, &["brauzer", "browser", "chrome", "firefox"]) {
        return Intent::OpenUrl {
            url: "https://www.google.com".to_string(),
            reply: "Brauzer ochilmoqda".to_string(),
        };
    }
    if contains_any(&norm, &["vs code", "vscode"]) {
        return Intent::LaunchApp {
            bins: vec!["code"],
            args: vec![],
            fallback_url: None,
            reply: "VS Code ochilmoqda".to_string(),
        };
    }

    if contains_any(&norm, &["soat", "vaqt"]) {
        let now = run_date_cmd("+%H:%M").unwrap_or_else(|| "aniqlanmadi".to_string());
        return Intent::SpeakReply {
            reply: format!("Hozir soat {now}"),
            close_menu: false,
            open_menu: false,
        };
    }
    if contains_any(&norm, &["bugun", "sana"]) {
        let today = run_date_cmd("+%d.%m.%Y").unwrap_or_else(|| "aniqlanmadi".to_string());
        return Intent::SpeakReply {
            reply: format!("Bugungi sana {today}"),
            close_menu: false,
            open_menu: false,
        };
    }
    if contains_any(&norm, &["batareya", "zaryad"]) {
        let reply = read_battery_percent()
            .map(|pct| format!("Batareya quvvati {pct} foiz"))
            .unwrap_or_else(|| "Batareya ma'lumoti topilmadi".to_string());
        return Intent::SpeakReply {
            reply,
            close_menu: false,
            open_menu: false,
        };
    }

    if contains_any(&norm, &["yop", "uxla", "dam ol", "xayr", "ko'rishguncha"]) {
        return Intent::SpeakReply {
            reply: "Xo'p, shu yerdaman".to_string(),
            close_menu: true,
            open_menu: false,
        };
    }
    if contains_any(&norm, &["menyu"]) {
        return Intent::SpeakReply {
            reply: "Mana asosiy menyu".to_string(),
            close_menu: false,
            open_menu: true,
        };
    }
    if contains_any(&norm, &["isming", "kimsan", "o'zing haqingda"]) {
        return Intent::SpeakReply {
            reply: "Men Mimo, sizning kichik desktop yordamchingizman.".to_string(),
            close_menu: false,
            open_menu: false,
        };
    }
    if contains_any(&norm, &["qalaysan", "qandaysan", "nima gap", "salom", "assalom"]) {
        return Intent::SpeakReply {
            reply: "Salom! Men yaxshiman, sizga qanday yordam beray?".to_string(),
            close_menu: false,
            open_menu: true,
        };
    }
    if contains_any(&norm, &["rahmat", "raxmat"]) {
        return Intent::SpeakReply {
            reply: "Arzimaydi!".to_string(),
            close_menu: false,
            open_menu: false,
        };
    }

    Intent::Unknown {
        heard: command_text.trim().to_string(),
    }
}

pub fn execute_intent(intent: Intent) -> ActionOutcome {
    match intent {
        Intent::WakeOnly => ActionOutcome {
            reply: "Labbay! Eshitaman.".to_string(),
            open_menu: true,
            close_menu: false,
            succeeded: true,
        },
        Intent::OpenUrl { url, reply } => match open_url_xdg(&url) {
            Ok(()) => ActionOutcome {
                reply,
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
        Intent::LaunchApp {
            bins,
            args,
            fallback_url,
            reply,
        } => {
            for bin in bins {
                if spawn_detached(bin, &args).is_ok() {
                    return ActionOutcome {
                        reply,
                        open_menu: false,
                        close_menu: false,
                        succeeded: true,
                    };
                }
            }
            if let Some(url) = fallback_url {
                if open_url_xdg(url).is_ok() {
                    return ActionOutcome {
                        reply,
                        open_menu: false,
                        close_menu: false,
                        succeeded: true,
                    };
                }
            }
            ActionOutcome {
                reply: "Dasturni ochib bo'lmadi".to_string(),
                open_menu: false,
                close_menu: false,
                succeeded: false,
            }
        }
        Intent::SpeakReply {
            reply,
            close_menu,
            open_menu,
        } => ActionOutcome {
            reply,
            open_menu,
            close_menu,
            succeeded: true,
        },
        Intent::Unknown { heard } => ActionOutcome {
            reply: format!("Tushundim: \"{heard}\", lekin bu buyruq hali qo'shilmagan."),
            open_menu: false,
            close_menu: false,
            succeeded: false,
        },
    }
}

fn contains_any(text: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| text.contains(n))
}

fn extract_search_query(norm: &str, stop_words: &[&str]) -> String {
    norm.split_whitespace()
        .filter(|w| !stop_words.contains(w))
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

pub fn open_url_xdg(url: &str) -> Result<(), String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("Faqat HTTP/HTTPS havolalariga ruxsat beriladi".to_string());
    }
    spawn_detached("xdg-open", &[url.to_string()])
        .map_err(|e| format!("Havolani ochib bo'lmadi: {e}"))
}

pub fn spawn_detached(bin: &str, args: &[String]) -> std::io::Result<()> {
    Command::new(bin)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok(())
}

pub fn run_date_cmd(fmt: &str) -> Option<String> {
    let output = Command::new("date").arg(fmt).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let val = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!val.is_empty()).then_some(val)
}

pub fn read_battery_percent() -> Option<String> {
    let entries = fs::read_dir("/sys/class/power_supply").ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name();
        if name.to_string_lossy().starts_with("BAT") {
            let cap = fs::read_to_string(entry.path().join("capacity")).ok()?;
            return Some(cap.trim().to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_wake_and_inline_youtube_command() {
        let (woke, rest) = strip_wake_word("himimo youtubeiga kirib");
        assert!(woke);
        assert_eq!(rest, "youtubeiga kirib");

        let intent = parse_intent(&rest);
        assert_eq!(
            intent,
            Intent::OpenUrl {
                url: "https://www.youtube.com".to_string(),
                reply: "YouTube ochilmoqda".to_string(),
            }
        );
    }

    #[test]
    fn detects_standalone_wake_word() {
        let (woke, rest) = strip_wake_word("Hi, Mimo!");
        assert!(woke);
        assert!(rest.is_empty());
    }

    #[test]
    fn parses_youtube_search_query() {
        let intent = parse_intent("youtube dan lofi music qidir");
        assert_eq!(
            intent,
            Intent::OpenUrl {
                url: "https://www.youtube.com/results?search_query=lofi+music".to_string(),
                reply: "YouTube'da lofi music qidirilmoqda".to_string(),
            }
        );
    }
}
