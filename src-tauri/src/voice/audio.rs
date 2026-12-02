use std::process::Stdio;
use tokio::io::AsyncReadExt;
use tokio::process::{Child, Command};

pub const SAMPLE_RATE: u32 = 16_000;
pub const CHUNK_SAMPLES: usize = 1600; // 100ms at 16kHz
pub const CHUNK_BYTES: usize = CHUNK_SAMPLES * 2;
pub const VAD_RMS_THRESHOLD: f32 = 420.0;

/// Encodes 16-bit mono PCM samples into an in-memory RIFF/WAV buffer.
pub fn pcm16_to_wav(samples: &[i16], sample_rate: u32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let riff_len = 36 + data_len;
    let byte_rate = sample_rate * 2;

    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_len.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &sample in samples {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

pub fn bytes_to_i16_le(bytes: &[u8], out: &mut Vec<i16>) {
    out.clear();
    for pair in bytes.chunks_exact(2) {
        out.push(i16::from_le_bytes([pair[0], pair[1]]));
    }
}

pub fn compute_rms(samples: &[i16]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples.iter().map(|&s| (s as f64) * (s as f64)).sum();
    (sum_sq / samples.len() as f64).sqrt() as f32
}

/// Spawns PipeWire `pw-record` (with ALSA `arecord` fallback) outputting raw 16kHz mono s16le PCM.
pub fn spawn_mic_stream() -> Result<Child, String> {
    let pw = Command::new("pw-record")
        .args(["--format=s16", "--rate=16000", "--channels=1", "-"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn();

    if let Ok(child) = pw {
        return Ok(child);
    }

    Command::new("arecord")
        .args(["-f", "S16_LE", "-r", "16000", "-c", "1", "-t", "raw", "-q", "-"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("Mikrofonni ochib bo'lmadi (pw-record/arecord): {e}"))
}

/// Plays a WAV buffer through PipeWire `pw-play` (with `aplay` fallback) and removes the temp file.
pub async fn play_wav_bytes(wav: &[u8]) -> Result<(), String> {
    let tmp_path = std::env::temp_dir().join(format!(
        "mimo_tts_{}_{}.wav",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)
    ));

    tokio::fs::write(&tmp_path, wav)
        .await
        .map_err(|e| format!("Audio fayl yozilmadi: {e}"))?;

    let status = Command::new("pw-play")
        .arg(&tmp_path)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await;

    let result = match status {
        Ok(s) if s.success() => Ok(()),
        _ => Command::new("aplay")
            .args(["-q"])
            .arg(&tmp_path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .await
            .map(|_| ())
            .map_err(|e| format!("Audio ijro etilmadi: {e}")),
    };

    let _ = tokio::fs::remove_file(&tmp_path).await;
    result
}

/// Captures a single spoken utterance for push-to-talk using local VAD endpoints.
pub async fn capture_single_utterance(max_ms: u64) -> Result<Vec<u8>, String> {
    let mut child = spawn_mic_stream()?;
    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Mikrofon oqimi topilmadi".to_string())?;

    let max_chunks = (max_ms / 100).max(10) as usize;
    let mut buf = vec![0u8; CHUNK_BYTES];
    let mut chunk_samples = Vec::with_capacity(CHUNK_SAMPLES);
    let mut pre_roll: Vec<i16> = Vec::with_capacity(CHUNK_SAMPLES * 3);
    let mut recorded: Vec<i16> = Vec::new();
    let mut speech_started = false;
    let mut silence_chunks = 0usize;

    for _ in 0..max_chunks {
        if stdout.read_exact(&mut buf).await.is_err() {
            break;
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
                recorded.extend_from_slice(&pre_roll);
                silence_chunks = 0;
            }
        } else {
            recorded.extend_from_slice(&chunk_samples);
            if rms < VAD_RMS_THRESHOLD {
                silence_chunks += 1;
                if silence_chunks >= 8 {
                    // ~800ms trailing silence -> utterance finished
                    break;
                }
            } else {
                silence_chunks = 0;
            }
        }
    }

    let _ = child.kill().await;

    if !speech_started || recorded.len() < SAMPLE_RATE as usize / 3 {
        return Err("Ovoz aniqlanmadi. Mikrofon ulanganini va balandligini tekshiring.".to_string());
    }

    Ok(pcm16_to_wav(&recorded, SAMPLE_RATE))
}
