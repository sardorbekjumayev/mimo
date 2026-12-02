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

## Ovozli boshqaruv va API kalitlari

Oqim: mikrofon → UzbekVoice (nutq → matn) → **Groq** (nima qilish kerakligini aniqlaydi) → Mimo bajaradi → UzbekVoice (javobni ovozga aylantiradi).

Kalitlarni **Mimo menyusi → Settings** bo'limida kiritish va istalgan vaqtda yangilash mumkin (qayta ishga tushirish shart emas):

- **Groq** — buyruqni tushunish uchun (console.groq.com). Saqlashdan oldin Groq'da tekshiriladi.
- **UzbekVoice** — nutqni tanish va ovozli javob uchun (uzbekvoice.ai).

Kalitlar `~/.config/mimo/secrets.json` (ruxsat `0600`) faylida saqlanadi, frontend'ga to'liq kalit hech qachon qaytarilmaydi (faqat `gsk_…a1b2` ko'rinishidagi qisqartma).
Kalit topish tartibi: Settings → `GROQ_API_KEY` / `UZBEKVOICE_API_KEY` muhit o'zgaruvchisi → `.env`.
