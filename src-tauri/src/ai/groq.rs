use crate::desktop::telegram::ContactEntry;
use serde::{Deserialize, Serialize};
use std::time::Duration;

const GROQ_CHAT_URL: &str = "https://api.groq.com/openai/v1/chat/completions";
const GROQ_MODELS_URL: &str = "https://api.groq.com/openai/v1/models";
const DEFAULT_GROQ_MODEL: &str = "openai/gpt-oss-20b";

/// Error text returned by `analyze_command` when Groq rejects the API key (401/403).
pub const GROQ_AUTH_ERROR: &str = "Groq API kaliti noto'g'ri yoki muddati tugagan";

/// Result of checking an API key against Groq.
pub enum KeyCheck {
    Valid,
    Rejected,
    /// Groq could not be reached or answered unexpectedly; the key's validity is unknown.
    Unknown(String),
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum BrainPlan {
    OpenUrl {
        url: String,
        #[serde(default)]
        reply: String,
    },
    LaunchApp {
        app: String,
        #[serde(default)]
        reply: String,
    },
    BrowserTab {
        tab_action: String,
        #[serde(default)]
        query_or_url: String,
        #[serde(default)]
        reply: String,
    },
    TypeAtCursor {
        text: String,
        #[serde(default)]
        press_enter: bool,
        #[serde(default)]
        reply: String,
    },
    DictationMode {
        enabled: bool,
        #[serde(default)]
        reply: String,
    },
    TelegramSend {
        recipient: String,
        message: String,
        #[serde(default)]
        auto_send: bool,
        #[serde(default)]
        reply: String,
    },
    SystemInfo {
        kind: String,
        #[serde(default)]
        reply: String,
    },
    UiControl {
        command: String,
        #[serde(default)]
        reply: String,
    },
    /// Multi-step task that needs looking at the screen and using mouse/keyboard.
    ScreenTask {
        goal: String,
        #[serde(default)]
        reply: String,
    },
    Speak {
        reply: String,
    },
}

#[derive(Serialize)]
struct GroqChatRequest<'a> {
    model: &'a str,
    temperature: f32,
    response_format: ResponseFormat<'a>,
    messages: Vec<ChatMessage<'a>>,
}

#[derive(Serialize)]
struct ResponseFormat<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
}

#[derive(Serialize)]
struct ChatMessage<'a> {
    role: &'a str,
    content: String,
}

#[derive(Deserialize)]
struct GroqChatResponse {
    choices: Vec<GroqChoice>,
}

#[derive(Deserialize)]
struct GroqChoice {
    message: GroqMsg,
}

#[derive(Deserialize)]
struct GroqMsg {
    content: String,
}

#[derive(Clone)]
pub struct GroqClient {
    http: reqwest::Client,
}

impl GroqClient {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { http }
    }

    /// Cheap authenticated call (`GET /models`) used to verify a key before saving it.
    pub async fn verify_key(&self, api_key: &str) -> KeyCheck {
        match self
            .http
            .get(GROQ_MODELS_URL)
            .header("Authorization", format!("Bearer {api_key}"))
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => KeyCheck::Valid,
            Ok(r) if matches!(r.status().as_u16(), 401 | 403) => KeyCheck::Rejected,
            Ok(r) => KeyCheck::Unknown(format!("Groq {} javob qaytardi", r.status().as_u16())),
            Err(e) => KeyCheck::Unknown(format!("tarmoq xatosi: {e}")),
        }
    }

    /// Model ids available to this key (used to recover when the vision model was retired).
    pub async fn list_models(&self, api_key: &str) -> Result<Vec<String>, String> {
        let resp = self
            .http
            .get(GROQ_MODELS_URL)
            .header("Authorization", format!("Bearer {api_key}"))
            .send()
            .await
            .map_err(|e| format!("Groq tarmoq xatosi: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Groq modellar ro'yxati xatosi ({})", resp.status().as_u16()));
        }
        let v: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
        Ok(v["data"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|m| m["id"].as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default())
    }

    /// One step of the screen-control agent: sends the current screenshot and returns the model's raw text.
    pub async fn vision_step(
        &self,
        api_key: &str,
        model: &str,
        system_prompt: &str,
        user_text: &str,
        jpeg_b64: &str,
    ) -> Result<String, String> {
        let build = |json_mode: bool| {
            let mut body = serde_json::json!({
                "model": model,
                "temperature": 0.1,
                "max_tokens": 500,
                "messages": [
                    {"role": "system", "content": system_prompt},
                    {"role": "user", "content": [
                        {"type": "text", "text": user_text},
                        {"type": "image_url", "image_url": {"url": format!("data:image/jpeg;base64,{jpeg_b64}")}}
                    ]}
                ]
            });
            if json_mode {
                body["response_format"] = serde_json::json!({"type": "json_object"});
            }
            body
        };

        let mut last_status = 0u16;
        for json_mode in [true, false] {
            let resp = self
                .http
                .post(GROQ_CHAT_URL)
                .timeout(Duration::from_secs(45))
                .header("Authorization", format!("Bearer {api_key}"))
                .json(&build(json_mode))
                .send()
                .await
                .map_err(|e| format!("Groq tarmoq xatosi: {e}"))?;

            let status = resp.status().as_u16();
            if matches!(status, 401 | 403) {
                return Err(GROQ_AUTH_ERROR.to_string());
            }
            // Some models reject JSON mode together with images: retry once without it.
            if status == 400 && json_mode {
                last_status = status;
                continue;
            }
            if !(200..300).contains(&status) {
                return Err(format!("Groq vision xatosi ({status})"));
            }

            let value: serde_json::Value = resp
                .json()
                .await
                .map_err(|e| format!("Groq javobini o'qishda xato: {e}"))?;
            return value["choices"][0]["message"]["content"]
                .as_str()
                .map(|s| s.to_string())
                .ok_or_else(|| "Groq bo'sh javob qaytardi".to_string());
        }
        Err(format!(
            "Groq vision modeli so'rovni qabul qilmadi ({last_status}). Model nomini tekshiring: MIMO_VISION_MODEL"
        ))
    }

    /// Analyzes a user's spoken/written request using Groq LLM and returns a structured action plan.
    pub async fn analyze_command(
        &self,
        api_key: &str,
        user_text: &str,
        contacts: &[ContactEntry],
    ) -> Result<BrainPlan, String> {
        let contacts_summary = if contacts.is_empty() {
            "None saved yet".to_string()
        } else {
            contacts
                .iter()
                .map(|c| {
                    let target = c
                        .username
                        .as_deref()
                        .filter(|s| !s.is_empty())
                        .or(c.phone.as_deref())
                        .unwrap_or("");
                    format!("{} ({})", c.name, target)
                })
                .collect::<Vec<_>>()
                .join(", ")
        };

        let system_prompt = format!(
            r#"You are Mimo's action planner on Ubuntu Linux. The user speaks Uzbek (Latin/Cyrillic), Russian, or English; speech-to-text may have minor phonetic errors (e.g. "himimo", "youtubeiga", "telegiramda", "gugl").
Return ONLY a single valid JSON object matching ONE of these action schemas:

1. Open a website or search in a new browser tab:
{{"action":"open_url","url":"https://...","reply":"short Uzbek reply"}}
- For YouTube: "https://www.youtube.com" or "https://www.youtube.com/results?search_query=..."
- For Google search: "https://www.google.com/search?q=..."

2. Control the currently open browser tab (Google/Chrome/Firefox):
{{"action":"browser_tab","tab_action":"search_in_tab|open_in_tab|new_tab|close_tab|next_tab|prev_tab|reload|scroll_down|scroll_up|back|forward","query_or_url":"...","reply":"short Uzbek reply"}}
- Use this when the user specifically mentions working with the open tab ("ochiq tab", "shu tabda", "yangi tab", "tabni yop", "keyingi tab", "yangila", "pastga tush", "orqaga").

3. Launch an Ubuntu desktop app:
{{"action":"launch_app","app":"terminal|calculator|files|settings|browser|telegram|vscode","reply":"short Uzbek reply"}}

4. Type/paste text right where the user's cursor is placed:
{{"action":"type_at_cursor","text":"exact text to type","press_enter":false,"reply":"short Uzbek reply"}}
- Use when user asks to write/type something at cursor ("shuni yoz", "kursor turgan joyga yoz", "deb yoz").

5. Toggle continuous Dictation mode (everything spoken gets typed at cursor):
{{"action":"dictation_mode","enabled":true,"reply":"short Uzbek reply"}}
- Use when user says "yozib bor", "diktovka yoq", "dictation start/stop", "yozishni to'xtat".

6. Send a Telegram message to a person:
{{"action":"telegram_send","recipient":"name or @username","message":"clean message text to send","auto_send":false,"reply":"short Uzbek confirmation question in Uzbek"}}
- Saved Telegram contacts: [{contacts_summary}]
- Extract the clean recipient name (strip Uzbek suffixes like -ga/-ka/-qa, e.g. "Aliga" -> "Ali") and the clean message body (without "deb yoz"/"deb yubor").
- Set auto_send=true ONLY if user explicitly says to send without asking; otherwise false so Mimo confirms first.

7. System info:
{{"action":"system_info","kind":"time|date|battery","reply":""}}

8. Mimo UI control:
{{"action":"ui_control","command":"open_menu|close_menu|exit","reply":"short Uzbek reply"}}

9. Do something on the screen by LOOKING at it and using the mouse/keyboard (multi-step computer control):
{{"action":"screen_task","goal":"clear, complete instruction in English describing what to accomplish","reply":"short Uzbek reply like 'Hozir bajaraman'"}}
- Use this when the request needs interacting with what is currently on screen or with a website/app UI: clicking buttons, filling forms, picking a search result, playing a specific video, scrolling and reading, switching windows, moving files, changing app settings, describing or reading what is on the screen ("ekranda nima bor?"), etc.
- Prefer actions 1-8 when they fully cover the request; use screen_task for everything else that is a computer task.

10. General conversation / question / greeting:
{{"action":"speak","reply":"friendly, concise natural Uzbek reply"}}

Always keep "reply" short, natural Uzbek (1-2 sentences)."#
        );

        let body = GroqChatRequest {
            model: DEFAULT_GROQ_MODEL,
            temperature: 0.1,
            response_format: ResponseFormat { kind: "json_object" },
            messages: vec![
                ChatMessage {
                    role: "system",
                    content: system_prompt,
                },
                ChatMessage {
                    role: "user",
                    content: user_text.to_string(),
                },
            ],
        };

        let resp = self
            .http
            .post(GROQ_CHAT_URL)
            .header("Authorization", format!("Bearer {api_key}"))
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Groq tarmoq xatosi: {e}"))?;

        let status = resp.status();
        if matches!(status.as_u16(), 401 | 403) {
            return Err(GROQ_AUTH_ERROR.to_string());
        }
        if !status.is_success() {
            return Err(format!("Groq API xatosi ({})", status.as_u16()));
        }

        let parsed: GroqChatResponse = resp
            .json()
            .await
            .map_err(|e| format!("Groq javobini o'qishda xato: {e}"))?;

        let content = parsed
            .choices
            .into_iter()
            .next()
            .map(|c| c.message.content)
            .ok_or_else(|| "Groq bo'sh javob qaytardi".to_string())?;

        serde_json::from_str::<BrainPlan>(&content)
            .map_err(|e| format!("Groq rejasini tahlil qilishda xato: {e}"))
    }
}
