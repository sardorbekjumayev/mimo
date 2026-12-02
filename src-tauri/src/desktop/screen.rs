//! Screenshot capture for the screen-control agent.
//!
//! Tries the common Linux screenshot tools in order (Wayland and X11), then downscales
//! and JPEG-encodes the result with gdk-pixbuf (already linked through GTK) so the image
//! stays small enough to send to the vision model.

use gdk::gdk_pixbuf::{prelude::*, Pixbuf};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

pub struct Screenshot {
    /// Base64 JPEG (no data-URI prefix).
    pub jpeg_b64: String,
    /// Dimensions of the *encoded* image; the model's coordinates refer to this size.
    pub width: i32,
    pub height: i32,
}

fn temp_shot_path() -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .unwrap_or_else(std::env::temp_dir);
    dir.join(format!(
        "mimo_screen_{}_{}.png",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)
    ))
}

async fn run_tool(bin: &str, args: &[&str], out: &Path) -> bool {
    let mut cmd = Command::new(bin);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let status = tokio::time::timeout(Duration::from_secs(8), cmd.status()).await;
    matches!(status, Ok(Ok(s)) if s.success())
        && std::fs::metadata(out).map(|m| m.len() > 0).unwrap_or(false)
}

/// Grabs the whole screen into `out` using whichever tool is available.
async fn grab_to_file(out: &Path) -> Result<(), String> {
    let o = out.to_string_lossy().to_string();
    let candidates: Vec<(&str, Vec<&str>)> = vec![
        ("grim", vec![o.as_str()]),
        ("gnome-screenshot", vec!["-f", o.as_str()]),
        ("spectacle", vec!["-b", "-n", "-f", "-o", o.as_str()]),
        ("scrot", vec!["-o", o.as_str()]),
        ("import", vec!["-window", "root", o.as_str()]),
    ];
    for (bin, args) in candidates {
        if run_tool(bin, &args, out).await {
            return Ok(());
        }
    }
    Err("Ekran suratini olib bo'lmadi. Quyidagilardan birini o'rnating: gnome-screenshot, grim, scrot".to_string())
}

fn encode_jpeg(path: &Path, max_width: i32) -> Result<(Vec<u8>, i32, i32), String> {
    let (_, w, _h) = Pixbuf::file_info(path).ok_or_else(|| "Rasm formati noma'lum".to_string())?;
    let pixbuf = if w > max_width {
        Pixbuf::from_file_at_scale(path, max_width, -1, true)
    } else {
        Pixbuf::from_file(path)
    }
    .map_err(|e| format!("Rasmni o'qib bo'lmadi: {e}"))?;

    let jpeg = pixbuf
        .save_to_bufferv("jpeg", &[("quality", "72")])
        .map_err(|e| format!("JPEG kodlash xatosi: {e}"))?;
    Ok((jpeg, pixbuf.width(), pixbuf.height()))
}

pub async fn capture(max_width: i32) -> Result<Screenshot, String> {
    let path = temp_shot_path();
    let grabbed = grab_to_file(&path).await;
    if let Err(e) = grabbed {
        let _ = std::fs::remove_file(&path);
        return Err(e);
    }

    let p = path.clone();
    let encoded = tokio::task::spawn_blocking(move || encode_jpeg(&p, max_width))
        .await
        .map_err(|e| e.to_string());
    // Screenshots can contain private data: never leave them on disk.
    let _ = std::fs::remove_file(&path);

    let (jpeg, width, height) = encoded??;
    Ok(Screenshot {
        jpeg_b64: base64_encode(&jpeg),
        width,
        height,
    })
}

fn base64_encode(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(T[(n >> 18 & 63) as usize] as char);
        out.push(T[(n >> 12 & 63) as usize] as char);
        out.push(if chunk.len() > 1 { T[(n >> 6 & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[(n & 63) as usize] as char } else { '=' });
    }
    out
}
