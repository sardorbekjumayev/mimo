use crate::core::app_state::{
    persist_position, AppState, CharacterState, HorizontalSide, SavedPosition, VerticalSide,
    COMPACT_HEIGHT, COMPACT_WIDTH, EXPANDED_HEIGHT, EXPANDED_WIDTH,
};
use serde::Serialize;
use std::fs;
use tauri::{AppHandle, Emitter, LogicalSize, PhysicalPosition, Position, Size, State, WebviewWindow};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MenuLayoutResponse {
    pub expanded: bool,
    pub character_state: CharacterState,
    pub side: HorizontalSide,
    pub vertical: VerticalSide,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceStats {
    pub pid: u32,
    pub vm_rss_kb: u64,
    pub vm_hwm_kb: u64,
}

/// Positions the compact window in the bottom-right corner or restores its last saved position.
pub fn position_initial_window(window: &WebviewWindow, state: &AppState) {
    let scale = window.scale_factor().unwrap_or(1.0);
    let compact_phys_w = (COMPACT_WIDTH * scale).round() as i32;
    let compact_phys_h = (COMPACT_HEIGHT * scale).round() as i32;

    let saved = state
        .inner
        .lock()
        .ok()
        .and_then(|guard| guard.compact_position);

    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten());

    let target = if let Some(pos) = saved {
        Some(PhysicalPosition::new(pos.x, pos.y))
    } else if let Some(monitor) = monitor {
        let mon_pos = monitor.position();
        let mon_size = monitor.size();
        let margin_x = (24.0 * scale).round() as i32;
        let margin_y = (48.0 * scale).round() as i32;
        let x = mon_pos.x + mon_size.width as i32 - compact_phys_w - margin_x;
        let y = mon_pos.y + mon_size.height as i32 - compact_phys_h - margin_y;
        Some(PhysicalPosition::new(x.max(mon_pos.x), y.max(mon_pos.y)))
    } else {
        None
    };

    if let Some(pos) = target {
        let _ = window.set_position(Position::Physical(pos));
        if let Ok(mut guard) = state.inner.lock() {
            guard.compact_position = Some(SavedPosition { x: pos.x, y: pos.y });
        }
    }

    let _ = window.set_always_on_top(true);
    let _ = window.show();
}

#[tauri::command]
pub fn set_menu_expanded(
    window: WebviewWindow,
    state: State<'_, AppState>,
    expanded: bool,
) -> Result<MenuLayoutResponse, String> {
    set_menu_expanded_internal(&window, &state, expanded)
}

/// Resizes and anchors the Mimo window between compact and expanded states.
pub fn set_menu_expanded_internal(
    window: &WebviewWindow,
    state: &AppState,
    expanded: bool,
) -> Result<MenuLayoutResponse, String> {
    let scale = window.scale_factor().unwrap_or(1.0);
    let dw = ((EXPANDED_WIDTH - COMPACT_WIDTH) * scale).round() as i32;
    let dh = ((EXPANDED_HEIGHT - COMPACT_HEIGHT) * scale).round() as i32;

    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten());

    let (mon_x, mon_y, mon_w, mon_h) = if let Some(monitor) = monitor {
        let p = monitor.position();
        let s = monitor.size();
        (p.x, p.y, s.width as i32, s.height as i32)
    } else {
        (0, 0, 1920, 1080)
    };

    let current_pos = window.outer_position().ok();

    let mut guard = state.inner.lock().map_err(|e| e.to_string())?;

    if expanded == guard.menu_open {
        return Ok(MenuLayoutResponse {
            expanded: guard.menu_open,
            character_state: guard.character_state,
            side: guard.menu_side,
            vertical: guard.menu_vertical,
        });
    }

    if expanded {
        let compact_pos = current_pos
            .map(|p| SavedPosition { x: p.x, y: p.y })
            .or(guard.compact_position)
            .unwrap_or(SavedPosition { x: 0, y: 0 });
        guard.compact_position = Some(compact_pos);

        // Open menu toward available monitor space while keeping Mimo stationary.
        let side = if compact_pos.x - dw >= mon_x {
            HorizontalSide::Left
        } else {
            HorizontalSide::Right
        };
        let vertical = if compact_pos.y - dh >= mon_y {
            VerticalSide::Top
        } else {
            VerticalSide::Bottom
        };

        let new_x = match side {
            HorizontalSide::Left => (compact_pos.x - dw).max(mon_x),
            HorizontalSide::Right => compact_pos
                .x
                .min(mon_x + mon_w - (EXPANDED_WIDTH * scale).round() as i32)
                .max(mon_x),
        };
        let new_y = match vertical {
            VerticalSide::Top => (compact_pos.y - dh).max(mon_y),
            VerticalSide::Bottom => compact_pos
                .y
                .min(mon_y + mon_h - (EXPANDED_HEIGHT * scale).round() as i32)
                .max(mon_y),
        };

        let _ = window.set_size(Size::Logical(LogicalSize::new(
            EXPANDED_WIDTH,
            EXPANDED_HEIGHT,
        )));
        let _ = window.set_position(Position::Physical(PhysicalPosition::new(new_x, new_y)));

        guard.menu_open = true;
        guard.menu_side = side;
        guard.menu_vertical = vertical;
        guard.character_state = CharacterState::Active;
    } else {
        let target_compact = if let Some(pos) = current_pos {
            let cx = match guard.menu_side {
                HorizontalSide::Left => pos.x + dw,
                HorizontalSide::Right => pos.x,
            };
            let cy = match guard.menu_vertical {
                VerticalSide::Top => pos.y + dh,
                VerticalSide::Bottom => pos.y,
            };
            Some(SavedPosition { x: cx, y: cy })
        } else {
            guard.compact_position
        };

        let _ = window.set_size(Size::Logical(LogicalSize::new(
            COMPACT_WIDTH,
            COMPACT_HEIGHT,
        )));

        if let Some(pos) = target_compact {
            let _ = window.set_position(Position::Physical(PhysicalPosition::new(pos.x, pos.y)));
            guard.compact_position = Some(pos);
            persist_position(pos);
        }

        guard.menu_open = false;
        guard.character_state = CharacterState::Idle;
    }

    let response = MenuLayoutResponse {
        expanded: guard.menu_open,
        character_state: guard.character_state,
        side: guard.menu_side,
        vertical: guard.menu_vertical,
    };
    drop(guard);
    let _ = window.emit("window://layout", &response);
    Ok(response)
}

#[tauri::command]
pub fn start_drag(window: WebviewWindow) -> Result<(), String> {
    window.start_dragging().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_window_position(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let pos = window.outer_position().map_err(|e| e.to_string())?;
    let scale = window.scale_factor().unwrap_or(1.0);
    let dw = ((EXPANDED_WIDTH - COMPACT_WIDTH) * scale).round() as i32;
    let dh = ((EXPANDED_HEIGHT - COMPACT_HEIGHT) * scale).round() as i32;

    let mut guard = state.inner.lock().map_err(|e| e.to_string())?;
    let compact = if guard.menu_open {
        SavedPosition {
            x: match guard.menu_side {
                HorizontalSide::Left => pos.x + dw,
                HorizontalSide::Right => pos.x,
            },
            y: match guard.menu_vertical {
                VerticalSide::Top => pos.y + dh,
                VerticalSide::Bottom => pos.y,
            },
        }
    } else {
        SavedPosition { x: pos.x, y: pos.y }
    };

    guard.compact_position = Some(compact);
    persist_position(compact);
    Ok(())
}

#[tauri::command]
pub fn set_character_state(
    state: State<'_, AppState>,
    new_state: CharacterState,
) -> Result<CharacterState, String> {
    let mut guard = state.inner.lock().map_err(|e| e.to_string())?;
    guard.character_state = new_state;
    Ok(guard.character_state)
}

#[tauri::command]
pub fn get_resource_stats() -> Result<ResourceStats, String> {
    let pid = std::process::id();
    let status = fs::read_to_string("/proc/self/status").map_err(|e| e.to_string())?;
    let mut vm_rss_kb = 0;
    let mut vm_hwm_kb = 0;

    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            vm_rss_kb = parse_kb(rest);
        } else if let Some(rest) = line.strip_prefix("VmHWM:") {
            vm_hwm_kb = parse_kb(rest);
        }
    }

    Ok(ResourceStats {
        pid,
        vm_rss_kb,
        vm_hwm_kb,
    })
}

#[tauri::command]
pub fn exit_app(app: AppHandle) {
    app.exit(0);
}

fn parse_kb(raw: &str) -> u64 {
    raw.split_whitespace()
        .next()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0)
}
