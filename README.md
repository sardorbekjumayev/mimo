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

## Ekranni boshqarish (Jarvis rejimi)

Oddiy buyruqlar (sayt ochish, ilova ishga tushirish, Telegram va h.k.) bilan qoplanmaydigan har qanday vazifani Mimo ekranga qarab, sichqoncha va klaviatura bilan o'zi bajaradi. Masalan: "YouTube'da shu qo'shiqni top va qo'y", "ekranda nima bor?", "ochiq saytda formani to'ldir".

Ishlash sikli: ekran surati → Groq vision modeli keyingi bitta amalni tanlaydi → Mimo uni virtual sichqoncha/klaviatura (`/dev/uinput`) bilan bajaradi → yana ekranga qaraydi. Eng ko'pi bilan 20 qadam.

**Xavfsizlik**
- To'xtatish: Mimo ishlayotganda uning ustiga bosing, menyudagi "To'xtatish" tugmasi yoki "to'xta" deb yozing/ayting.
- Xavfli qadamlar (fayl o'chirish, xabar/pul yuborish, `sudo`/`rm` va h.k.) oldin Mimo menyuda ruxsat so'raydi; 45 soniyada javob bo'lmasa bajarilmaydi.
- Mimo parol, 2FA kodi va karta ma'lumotini kiritmaydi; kerak bo'lsa to'xtab, sizdan so'raydi.
- Ekran suratlari Groq'ga yuboriladi (diskda saqlanmaydi). Settings → "Ekranni boshqarish" orqali butunlay o'chirish mumkin.

**Talablar**
- Ekran surati uchun: `sudo apt install gnome-screenshot` (yoki `grim` / `scrot`).
- `/dev/uinput` ruxsati (bir marta, keyin qayta kiring):

```bash
echo 'KERNEL=="uinput", GROUP="input", MODE="0660", OPTIONS+="static_node=uinput"' | sudo tee /etc/udev/rules.d/99-mimo-uinput.rules
sudo udevadm control --reload-rules && sudo udevadm trigger
sudo usermod -aG input $USER
```

- Vision modeli `meta-llama/llama-4-scout-17b-16e-instruct`. Groq uni almashtirsa, `MIMO_VISION_MODEL` muhit o'zgaruvchisi yoki `~/.config/mimo/settings.json` dagi `vision_model` orqali o'zgartiring.
- Sichqoncha bitta (asosiy) monitor uchun sozlangan.
