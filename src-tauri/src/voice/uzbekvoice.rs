use reqwest::multipart::{Form, Part};
use serde::{Deserialize, Serialize};
use std::time::Duration;

const STT_URL: &str = "https://uzbekvoice.ai/api/v1/stt";
const TTS_URL: &str = "https://uzbekvoice.ai/api/v1/tts";

#[derive(Clone)]
pub struct UzbekVoiceClient {
    http: reqwest::Client,
}

#[derive(Debug, Deserialize)]
struct SttResponse {
    result: Option<SttResult>,
}

#[derive(Debug, Deserialize)]
struct SttResult {
    text: Option<String>,
    conversation_text: Option<String>,
}

#[derive(Debug, Serialize)]
struct TtsRequest<'a> {
    text: &'a str,
    model: &'a str,
    blocking: &'a str,
}

#[derive(Debug, Deserialize)]
struct TtsResponse {
    result: Option<TtsResult>,
}

#[derive(Debug, Deserialize)]
struct TtsResult {
    url: Option<String>,
}

impl UzbekVoiceClient {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { http }
    }

    /// Converts WAV audio bytes into Uzbek text using UzbekVoice STT API.
    pub async fn speech_to_text(&self, api_key: &str, wav_bytes: Vec<u8>) -> Result<String, String> {
        let file_part = Part::bytes(wav_bytes)
            .file_name("speech.wav")
            .mime_str("audio/wav")
            .map_err(|e| e.to_string())?;

        let form = Form::new()
            .text("language", "uz")
            .text("model", "general")
            .text("blocking", "true")
            .text("return_offsets", "false")
            .text("run_diarization", "false")
            .part("file", file_part);

        let resp = self
            .http
            .post(STT_URL)
            .header("Authorization", api_key)
            .multipart(form)
            .send()
            .await
            .map_err(|e| format!("STT tarmoq xatosi: {e}"))?;

        let status = resp.status();
        if !status.is_success() {
            return Err(format_api_error("STT", status.as_u16()));
        }

        let parsed: SttResponse = resp
            .json()
            .await
            .map_err(|e| format!("STT javobini o'qishda xato: {e}"))?;

        let text = parsed
            .result
            .and_then(|r| {
                r.text
                    .filter(|t| !t.trim().is_empty())
                    .or(r.conversation_text)
            })
            .unwrap_or_default()
            .trim()
            .to_string();

        Ok(text)
    }

    /// Synthesizes Uzbek text into WAV audio bytes via UzbekVoice TTS API.
    pub async fn text_to_speech(
        &self,
        api_key: &str,
        text: &str,
        model: &str,
    ) -> Result<Vec<u8>, String> {
        let body = TtsRequest {
            text,
            model,
            blocking: "true",
        };

        let resp = self
            .http
            .post(TTS_URL)
            .header("Authorization", api_key)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("TTS tarmoq xatosi: {e}"))?;

        let status = resp.status();
        if !status.is_success() {
            return Err(format_api_error("TTS", status.as_u16()));
        }

        let parsed: TtsResponse = resp
            .json()
            .await
            .map_err(|e| format!("TTS javobini o'qishda xato: {e}"))?;

        let audio_url = parsed
            .result
            .and_then(|r| r.url)
            .filter(|u| !u.is_empty())
            .ok_or_else(|| "TTS audio havolasi qaytmadi".to_string())?;

        let audio_resp = self
            .http
            .get(&audio_url)
            .send()
            .await
            .map_err(|e| format!("TTS audio yuklash xatosi: {e}"))?;

        if !audio_resp.status().is_success() {
            return Err(format!("TTS audio yuklanmadi ({})", audio_resp.status()));
        }

        let bytes = audio_resp
            .bytes()
            .await
            .map_err(|e| format!("TTS audio oqimi xatosi: {e}"))?;

        Ok(bytes.to_vec())
    }
}

fn format_api_error(kind: &str, status: u16) -> String {
    match status {
        401 | 403 => format!("{kind} API kaliti noto'g'ri yoki ruxsat yo'q ({status})"),
        402 => format!("{kind} balans yetarli emas ({status})"),
        429 => format!("{kind} so'rovlar limiti oshdi ({status})"),
        _ => format!("{kind} server xatosi ({status})"),
    }
}
