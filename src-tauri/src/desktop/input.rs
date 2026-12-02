use std::fs::{File, OpenOptions};
use std::io::Write;
use std::mem::size_of;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Manager};

// Linux input / uinput constants (x86_64)
pub(crate) const UI_SET_EVBIT: libc::c_ulong = 0x4004_5564;
pub(crate) const UI_SET_KEYBIT: libc::c_ulong = 0x4004_5565;
pub(crate) const UI_DEV_SETUP: libc::c_ulong = 0x405c_5503;
pub(crate) const UI_DEV_CREATE: libc::c_ulong = 0x5501;
pub(crate) const UI_DEV_DESTROY: libc::c_ulong = 0x5502;

pub(crate) const EV_SYN: u16 = 0x00;
pub(crate) const EV_KEY: u16 = 0x01;
pub(crate) const SYN_REPORT: u16 = 0;

pub const KEY_TAB: u16 = 15;
pub const KEY_R: u16 = 19;
pub const KEY_T: u16 = 20;
pub const KEY_W: u16 = 17;
pub const KEY_ENTER: u16 = 28;
pub const KEY_LEFTCTRL: u16 = 29;
pub const KEY_F: u16 = 33;
pub const KEY_L: u16 = 38;
pub const KEY_LEFTSHIFT: u16 = 42;
pub const KEY_V: u16 = 47;
pub const KEY_LEFTALT: u16 = 56;
pub const KEY_F5: u16 = 63;
pub const KEY_PAGEUP: u16 = 104;
pub const KEY_LEFT: u16 = 105;
pub const KEY_RIGHT: u16 = 106;
pub const KEY_PAGEDOWN: u16 = 109;

#[repr(C)]
pub(crate) struct InputId {
    pub bustype: u16,
    pub vendor: u16,
    pub product: u16,
    pub version: u16,
}

#[repr(C)]
pub(crate) struct UinputSetup {
    pub id: InputId,
    pub name: [u8; 80],
    pub ff_effects_max: u32,
}

#[repr(C)]
pub(crate) struct InputEvent {
    pub tv_sec: libc::time_t,
    pub tv_usec: libc::suseconds_t,
    pub type_: u16,
    pub code: u16,
    pub value: i32,
}

pub struct VirtualKeyboard {
    file: File,
}

impl VirtualKeyboard {
    /// Opens `/dev/uinput` and registers a virtual keyboard supporting navigation and paste combos.
    pub fn create() -> Result<Self, String> {
        let file = OpenOptions::new()
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open("/dev/uinput")
            .map_err(|e| format!("/dev/uinput ochilmadi: {e}"))?;

        let fd = file.as_raw_fd();
        unsafe {
            if libc::ioctl(fd, UI_SET_EVBIT, EV_SYN as libc::c_int) < 0
                || libc::ioctl(fd, UI_SET_EVBIT, EV_KEY as libc::c_int) < 0
            {
                return Err("uinput EVBIT sozlanmadi".to_string());
            }

            // Register every standard keyboard key (KEY_ESC..KEY_MICMUTE range subset).
            let keys: Vec<u16> = (1u16..=248).collect();
            for &key in &keys {
                if libc::ioctl(fd, UI_SET_KEYBIT, key as libc::c_int) < 0 {
                    return Err(format!("uinput KEYBIT ({key}) sozlanmadi"));
                }
            }

            let mut name = [0u8; 80];
            let label = b"Mimo Virtual Keyboard";
            name[..label.len()].copy_from_slice(label);

            let setup = UinputSetup {
                id: InputId {
                    bustype: 0x03, // BUS_USB
                    vendor: 0x1234,
                    product: 0x5678,
                    version: 1,
                },
                name,
                ff_effects_max: 0,
            };

            if libc::ioctl(fd, UI_DEV_SETUP, &setup as *const UinputSetup) < 0 {
                return Err("uinput UI_DEV_SETUP xatosi".to_string());
            }
            if libc::ioctl(fd, UI_DEV_CREATE) < 0 {
                return Err("uinput UI_DEV_CREATE xatosi".to_string());
            }
        }

        // Allow Wayland compositor time to bind the new virtual keyboard device.
        thread::sleep(Duration::from_millis(90));
        Ok(Self { file })
    }

    fn emit(&mut self, type_: u16, code: u16, value: i32) -> Result<(), String> {
        let ev = InputEvent {
            tv_sec: 0,
            tv_usec: 0,
            type_,
            code,
            value,
        };
        let bytes = unsafe {
            std::slice::from_raw_parts(&ev as *const InputEvent as *const u8, size_of::<InputEvent>())
        };
        self.file
            .write_all(bytes)
            .map_err(|e| format!("uinput yozish xatosi: {e}"))
    }

    fn syn(&mut self) -> Result<(), String> {
        self.emit(EV_SYN, SYN_REPORT, 0)
    }

    pub fn tap_key(&mut self, key: u16) -> Result<(), String> {
        self.emit(EV_KEY, key, 1)?;
        self.syn()?;
        thread::sleep(Duration::from_millis(12));
        self.emit(EV_KEY, key, 0)?;
        self.syn()?;
        Ok(())
    }

    pub fn send_combo(&mut self, modifiers: &[u16], key: u16) -> Result<(), String> {
        for &m in modifiers {
            self.emit(EV_KEY, m, 1)?;
        }
        self.syn()?;
        thread::sleep(Duration::from_millis(15));

        self.emit(EV_KEY, key, 1)?;
        self.syn()?;
        thread::sleep(Duration::from_millis(18));

        self.emit(EV_KEY, key, 0)?;
        self.syn()?;
        thread::sleep(Duration::from_millis(10));

        for &m in modifiers.iter().rev() {
            self.emit(EV_KEY, m, 0)?;
        }
        self.syn()?;
        Ok(())
    }
}

impl VirtualKeyboard {
    /// Presses all `keys` in order (modifiers first), then releases them in reverse order.
    pub fn press_chord(&mut self, keys: &[u16]) -> Result<(), String> {
        for &k in keys {
            self.emit(EV_KEY, k, 1)?;
            self.syn()?;
            thread::sleep(Duration::from_millis(12));
        }
        thread::sleep(Duration::from_millis(25));
        for &k in keys.iter().rev() {
            self.emit(EV_KEY, k, 0)?;
            self.syn()?;
            thread::sleep(Duration::from_millis(8));
        }
        Ok(())
    }
}

impl Drop for VirtualKeyboard {
    fn drop(&mut self) {
        unsafe {
            let _ = libc::ioctl(self.file.as_raw_fd(), UI_DEV_DESTROY);
        }
    }
}

/// Copies UTF-8 text into the system clipboard on Tauri's GTK main thread.
pub async fn set_clipboard_text(app: &AppHandle, text: &str) -> Result<(), String> {
    let text_owned = text.to_string();
    let (tx, rx) = tokio::sync::oneshot::channel();

    app.run_on_main_thread(move || {
        let cb = gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD);
        cb.set_text(&text_owned);
        cb.store();
        let _ = tx.send(());
    })
    .map_err(|e| format!("Clipboard xatosi: {e}"))?;

    rx.await.map_err(|e| format!("Clipboard kutish xatosi: {e}"))?;
    tokio::time::sleep(Duration::from_millis(45)).await;
    Ok(())
}

/// If Mimo's own window currently holds keyboard focus, switches focus back to the previous app.
pub async fn ensure_target_app_focused(app: &AppHandle) -> Result<(), String> {
    let mimo_focused = app
        .get_webview_window("main")
        .and_then(|w| w.is_focused().ok())
        .unwrap_or(false);

    if mimo_focused {
        tokio::task::spawn_blocking(|| {
            let mut kb = VirtualKeyboard::create()?;
            kb.send_combo(&[KEY_LEFTALT], KEY_TAB)
        })
        .await
        .map_err(|e| e.to_string())??;
        tokio::time::sleep(Duration::from_millis(240)).await;
    }

    Ok(())
}

/// Pastes text at the current cursor position in the active desktop window.
pub async fn paste_text_at_cursor(
    app: &AppHandle,
    text: &str,
    press_enter: bool,
) -> Result<(), String> {
    ensure_target_app_focused(app).await?;
    set_clipboard_text(app, text).await?;

    tokio::task::spawn_blocking(move || {
        let mut kb = VirtualKeyboard::create()?;
        kb.send_combo(&[KEY_LEFTCTRL], KEY_V)?;
        if press_enter {
            thread::sleep(Duration::from_millis(70));
            kb.tap_key(KEY_ENTER)?;
        }
        Ok::<(), String>(())
    })
    .await
    .map_err(|e| e.to_string())??;

    Ok(())
}

/// Executes a browser tab shortcut or address-bar action on the active browser window.
pub async fn perform_browser_tab_action(
    app: &AppHandle,
    tab_action: &str,
    query_or_url: &str,
) -> Result<String, String> {
    ensure_target_app_focused(app).await?;

    match tab_action {
        "search_in_tab" | "open_in_tab" => {
            let target = if query_or_url.starts_with("http://") || query_or_url.starts_with("https://") {
                query_or_url.to_string()
            } else if query_or_url.contains('.') && !query_or_url.contains(' ') {
                format!("https://{query_or_url}")
            } else {
                query_or_url.to_string()
            };
            set_clipboard_text(app, &target).await?;
            tokio::task::spawn_blocking(|| {
                let mut kb = VirtualKeyboard::create()?;
                kb.send_combo(&[KEY_LEFTCTRL], KEY_L)?;
                thread::sleep(Duration::from_millis(80));
                kb.send_combo(&[KEY_LEFTCTRL], KEY_V)?;
                thread::sleep(Duration::from_millis(60));
                kb.tap_key(KEY_ENTER)?;
                Ok::<(), String>(())
            })
            .await
            .map_err(|e| e.to_string())??;
            Ok(format!("Ochiq tabda bajarildi: {target}"))
        }
        "new_tab" => {
            send_single_shortcut(vec![KEY_LEFTCTRL], KEY_T).await?;
            Ok("Yangi tab ochildi".to_string())
        }
        "close_tab" => {
            send_single_shortcut(vec![KEY_LEFTCTRL], KEY_W).await?;
            Ok("Tab yopildi".to_string())
        }
        "next_tab" => {
            send_single_shortcut(vec![KEY_LEFTCTRL], KEY_TAB).await?;
            Ok("Keyingi tabga o'tildi".to_string())
        }
        "prev_tab" => {
            send_single_shortcut(vec![KEY_LEFTCTRL, KEY_LEFTSHIFT], KEY_TAB).await?;
            Ok("Oldingi tabga qaytildi".to_string())
        }
        "reload" => {
            send_single_shortcut(vec![], KEY_F5).await?;
            Ok("Sahifa yangilandi".to_string())
        }
        "scroll_down" => {
            send_single_shortcut(vec![], KEY_PAGEDOWN).await?;
            Ok("Pastga tushildi".to_string())
        }
        "scroll_up" => {
            send_single_shortcut(vec![], KEY_PAGEUP).await?;
            Ok("Yuqoriga chiqildi".to_string())
        }
        "back" => {
            send_single_shortcut(vec![KEY_LEFTALT], KEY_LEFT).await?;
            Ok("Oldingi sahifaga qaytildi".to_string())
        }
        "forward" => {
            send_single_shortcut(vec![KEY_LEFTALT], KEY_RIGHT).await?;
            Ok("Keyingi sahifaga o'tildi".to_string())
        }
        _ => Err(format!("Noma'lum tab buyrug'i: {tab_action}")),
    }
}

async fn send_single_shortcut(modifiers: Vec<u16>, key: u16) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let mut kb = VirtualKeyboard::create()?;
        if modifiers.is_empty() {
            kb.tap_key(key)
        } else {
            kb.send_combo(&modifiers, key)
        }
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(())
}
