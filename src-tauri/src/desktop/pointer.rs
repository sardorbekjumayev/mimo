//! Virtual absolute pointer (mouse) built on `/dev/uinput`. Works on both X11 and Wayland.

use super::input::{
    InputEvent, InputId, UinputSetup, EV_KEY, EV_SYN, SYN_REPORT, UI_DEV_CREATE, UI_DEV_DESTROY,
    UI_DEV_SETUP, UI_SET_EVBIT, UI_SET_KEYBIT,
};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::mem::size_of;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::thread;
use std::time::Duration;

const UI_SET_RELBIT: libc::c_ulong = 0x4004_5566;
const UI_SET_ABSBIT: libc::c_ulong = 0x4004_5567;
const UI_ABS_SETUP: libc::c_ulong = 0x401c_5504;

const EV_REL: u16 = 0x02;
const EV_ABS: u16 = 0x03;

const REL_HWHEEL: u16 = 0x06;
const REL_WHEEL: u16 = 0x08;
const ABS_X: u16 = 0x00;
const ABS_Y: u16 = 0x01;

const BTN_LEFT: u16 = 0x110;
const BTN_RIGHT: u16 = 0x111;
const BTN_MIDDLE: u16 = 0x112;

/// Absolute axis range; positions are expressed as a 0.0..=1.0 fraction of the screen.
const ABS_MAX: i32 = 32767;

#[repr(C)]
struct InputAbsInfo {
    value: i32,
    minimum: i32,
    maximum: i32,
    fuzz: i32,
    flat: i32,
    resolution: i32,
}

#[repr(C)]
struct UinputAbsSetup {
    code: u16,
    absinfo: InputAbsInfo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

impl MouseButton {
    fn code(self) -> u16 {
        match self {
            Self::Left => BTN_LEFT,
            Self::Right => BTN_RIGHT,
            Self::Middle => BTN_MIDDLE,
        }
    }
}

pub struct VirtualPointer {
    file: File,
}

impl VirtualPointer {
    pub fn create() -> Result<Self, String> {
        let file = OpenOptions::new()
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open("/dev/uinput")
            .map_err(|e| format!("/dev/uinput ochilmadi: {e}"))?;
        let fd = file.as_raw_fd();

        unsafe {
            for ev in [EV_SYN, EV_KEY, EV_REL, EV_ABS] {
                if libc::ioctl(fd, UI_SET_EVBIT, ev as libc::c_int) < 0 {
                    return Err("uinput EVBIT sozlanmadi".to_string());
                }
            }
            for key in [BTN_LEFT, BTN_RIGHT, BTN_MIDDLE] {
                if libc::ioctl(fd, UI_SET_KEYBIT, key as libc::c_int) < 0 {
                    return Err("uinput sichqoncha tugmasi sozlanmadi".to_string());
                }
            }
            for rel in [REL_WHEEL, REL_HWHEEL] {
                if libc::ioctl(fd, UI_SET_RELBIT, rel as libc::c_int) < 0 {
                    return Err("uinput g'ildirak sozlanmadi".to_string());
                }
            }
            for abs in [ABS_X, ABS_Y] {
                if libc::ioctl(fd, UI_SET_ABSBIT, abs as libc::c_int) < 0 {
                    return Err("uinput ABS o'qi sozlanmadi".to_string());
                }
            }

            let mut name = [0u8; 80];
            let label = b"Mimo Virtual Pointer";
            name[..label.len()].copy_from_slice(label);
            let setup = UinputSetup {
                id: InputId {
                    bustype: 0x03,
                    vendor: 0x1234,
                    product: 0x5679,
                    version: 1,
                },
                name,
                ff_effects_max: 0,
            };
            if libc::ioctl(fd, UI_DEV_SETUP, &setup as *const UinputSetup) < 0 {
                return Err("uinput UI_DEV_SETUP xatosi".to_string());
            }

            for axis in [ABS_X, ABS_Y] {
                let abs = UinputAbsSetup {
                    code: axis,
                    absinfo: InputAbsInfo {
                        value: 0,
                        minimum: 0,
                        maximum: ABS_MAX,
                        fuzz: 0,
                        flat: 0,
                        resolution: 0,
                    },
                };
                if libc::ioctl(fd, UI_ABS_SETUP, &abs as *const UinputAbsSetup) < 0 {
                    return Err("uinput UI_ABS_SETUP xatosi".to_string());
                }
            }

            if libc::ioctl(fd, UI_DEV_CREATE) < 0 {
                return Err("uinput UI_DEV_CREATE xatosi".to_string());
            }
        }

        // Give the compositor time to bind the new device.
        thread::sleep(Duration::from_millis(250));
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

    /// Moves the pointer to a position given as a fraction (0.0..=1.0) of the screen.
    pub fn move_to(&mut self, fx: f64, fy: f64) -> Result<(), String> {
        let to_abs = |f: f64| (f.clamp(0.0, 1.0) * ABS_MAX as f64).round() as i32;
        self.emit(EV_ABS, ABS_X, to_abs(fx))?;
        self.emit(EV_ABS, ABS_Y, to_abs(fy))?;
        self.syn()?;
        thread::sleep(Duration::from_millis(60));
        Ok(())
    }

    pub fn button_down(&mut self, button: MouseButton) -> Result<(), String> {
        self.emit(EV_KEY, button.code(), 1)?;
        self.syn()
    }

    pub fn button_up(&mut self, button: MouseButton) -> Result<(), String> {
        self.emit(EV_KEY, button.code(), 0)?;
        self.syn()
    }

    pub fn click(&mut self, button: MouseButton, count: u32) -> Result<(), String> {
        for i in 0..count.max(1) {
            if i > 0 {
                thread::sleep(Duration::from_millis(70));
            }
            self.button_down(button)?;
            thread::sleep(Duration::from_millis(40));
            self.button_up(button)?;
        }
        Ok(())
    }

    pub fn drag(&mut self, from: (f64, f64), to: (f64, f64)) -> Result<(), String> {
        self.move_to(from.0, from.1)?;
        self.button_down(MouseButton::Left)?;
        thread::sleep(Duration::from_millis(80));
        let steps = 12;
        for i in 1..=steps {
            let t = i as f64 / steps as f64;
            self.move_to(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t)?;
            thread::sleep(Duration::from_millis(15));
        }
        thread::sleep(Duration::from_millis(60));
        self.button_up(MouseButton::Left)
    }

    /// Scrolls by `notches` wheel clicks. Positive `vertical` scrolls up, positive `horizontal` right.
    pub fn scroll(&mut self, vertical: i32, horizontal: i32) -> Result<(), String> {
        let steps = vertical.abs().max(horizontal.abs());
        for _ in 0..steps {
            if vertical != 0 {
                self.emit(EV_REL, REL_WHEEL, vertical.signum())?;
            }
            if horizontal != 0 {
                self.emit(EV_REL, REL_HWHEEL, horizontal.signum())?;
            }
            self.syn()?;
            thread::sleep(Duration::from_millis(25));
        }
        Ok(())
    }
}

impl Drop for VirtualPointer {
    fn drop(&mut self) {
        unsafe {
            let _ = libc::ioctl(self.file.as_raw_fd(), UI_DEV_DESTROY);
        }
    }
}
