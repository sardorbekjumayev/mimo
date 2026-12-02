//! Maps human-readable shortcut strings ("ctrl+shift+t", "Return", "alt+left") to Linux key codes.

const LETTER_ROWS: [(&str, u16); 3] = [("qwertyuiop", 16), ("asdfghjkl", 30), ("zxcvbnm", 44)];

fn single_key(name: &str) -> Option<u16> {
    let n = name.trim().to_lowercase();

    // Letters follow the physical QWERTY rows.
    if n.chars().count() == 1 {
        let c = n.chars().next()?;
        for (row, first) in LETTER_ROWS {
            if let Some(i) = row.find(c) {
                return Some(first + i as u16);
            }
        }
        return match c {
            '1'..='9' => Some(2 + (c as u16 - '1' as u16)),
            '0' => Some(11),
            '-' => Some(12),
            '=' => Some(13),
            '[' => Some(26),
            ']' => Some(27),
            ';' => Some(39),
            '\'' => Some(40),
            '`' => Some(41),
            '\\' => Some(43),
            ',' => Some(51),
            '.' => Some(52),
            '/' => Some(53),
            ' ' => Some(57),
            _ => None,
        };
    }

    // Function keys.
    if let Some(num) = n.strip_prefix('f').and_then(|d| d.parse::<u16>().ok()) {
        return match num {
            1..=10 => Some(58 + num),
            11 => Some(87),
            12 => Some(88),
            _ => None,
        };
    }

    Some(match n.as_str() {
        "esc" | "escape" => 1,
        "backspace" => 14,
        "tab" => 15,
        "enter" | "return" => 28,
        "ctrl" | "control" | "lctrl" => 29,
        "shift" | "lshift" => 42,
        "rshift" => 54,
        "alt" | "lalt" => 56,
        "space" | "spacebar" => 57,
        "capslock" => 58,
        "rctrl" => 97,
        "altgr" | "ralt" => 100,
        "home" => 102,
        "up" => 103,
        "pageup" | "pgup" => 104,
        "left" => 105,
        "right" => 106,
        "end" => 107,
        "down" => 108,
        "pagedown" | "pgdn" => 109,
        "insert" => 110,
        "delete" | "del" => 111,
        "super" | "meta" | "win" | "windows" | "cmd" => 125,
        _ => return None,
    })
}

fn is_modifier(code: u16) -> bool {
    matches!(code, 29 | 42 | 54 | 56 | 97 | 100 | 125)
}

/// Parses "ctrl+shift+t" into key codes ordered modifiers-first.
pub fn parse_chord(spec: &str) -> Result<Vec<u16>, String> {
    let mut codes = Vec::new();
    for part in spec.split('+') {
        // "ctrl++" style specs are not supported; an empty segment is a plain "+" typo.
        let code = single_key(part)
            .ok_or_else(|| format!("Noma'lum tugma: '{}'", part.trim()))?;
        codes.push(code);
    }
    if codes.is_empty() {
        return Err("Tugmalar ko'rsatilmagan".to_string());
    }
    // Stable sort: modifiers first, the rest keep their order.
    codes.sort_by_key(|&c| !is_modifier(c));
    Ok(codes)
}

/// True for combos that can close/destroy work and therefore need user confirmation.
pub fn is_destructive_chord(spec: &str) -> bool {
    let s = spec.to_lowercase().replace(' ', "");
    matches!(
        s.as_str(),
        "shift+delete" | "ctrl+shift+delete" | "ctrl+alt+delete" | "alt+f4" | "ctrl+q"
    )
}
