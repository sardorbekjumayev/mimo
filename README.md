# MIMO — Your Little AI Companion

Phase 1 (Desktop Foundation) implementation using **Rust + Tauri 2** with lightweight vanilla HTML/CSS/JS.

## Phase 1 Scope

- Transparent, borderless, always-on-top floating desktop window
- Soft, white, 3D-inspired Mimo character with large expressive eyes
- Lightweight CSS/timer idle float & natural blinking animations
- Draggable character with last-position persistence (`~/.config/mimo/window.json`)
- Click to open/close the compact main menu; click outside or `Esc` to collapse back to Idle

## Ubuntu Prerequisites

Tauri 2 on Ubuntu requires WebKitGTK and GTK development headers:

```bash
sudo apt update
sudo apt install -y \
  libwebkit2gtk-4.1-dev \
  build-essential \
  curl \
  wget \
  file \
  libxdo-dev \
  libssl-dev \
  libayatana-appindicator3-dev \
  librsvg2-dev
```

## Run & Build

```bash
# Development run
cargo run --manifest-path src-tauri/Cargo.toml

# Optimized release binary
cargo build --release --manifest-path src-tauri/Cargo.toml
```
