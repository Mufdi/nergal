use wezterm_input_types::{
    Handled, KeyCode, KeyEvent, KeyboardLedStatus, KittyKeyboardFlags, Modifiers, PhysKeyCode,
    RawKeyEvent,
};

use super::input::map_event;
use super::types::TerminalKeyEvent;

const DISAMBIGUATE: u16 = 1;
const ALTERNATE_KEYS: u16 = 4;
const ALL_KEYS: u16 = 8;

pub fn kitty_keys_active(flags: u16) -> bool {
    flags & (DISAMBIGUATE | ALL_KEYS) != 0
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    Legacy,
    Text,
    Direct(&'static [u8]),
    Escape,
    Kitty,
}

const NAMED_LEGACY_CODES: [&str; 14] = [
    "Delete",
    "Insert",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "ArrowUp",
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
    "NumLock",
    "ScrollLock",
    "CapsLock",
    "Pause",
];

pub fn route(event: &TerminalKeyEvent, flags: u16) -> Route {
    if !kitty_keys_active(flags) || map_event(event).is_none() {
        return Route::Legacy;
    }
    let all_keys = flags & ALL_KEYS != 0;
    let chord = event.ctrl || event.alt || event.meta;
    let modified = chord || event.shift;
    let code = event.code.as_str();

    match code {
        "NumpadEnter" if all_keys => Route::Kitty,
        "Enter" | "NumpadEnter" | "Tab" | "Backspace" => {
            if modified || all_keys {
                Route::Kitty
            } else {
                Route::Direct(plain_bytes(code))
            }
        }
        "Escape" => {
            if modified || all_keys {
                Route::Kitty
            } else {
                Route::Escape
            }
        }
        "IME" => text_char(event).map_or(Route::Legacy, |_| Route::Text),
        _ if NAMED_LEGACY_CODES.contains(&code) => Route::Legacy,
        _ => match function_number(code) {
            Some(n) if n >= 13 => Route::Kitty,
            Some(_) => Route::Legacy,
            None => text_route(event, flags, chord),
        },
    }
}

fn text_route(event: &TerminalKeyEvent, flags: u16, chord: bool) -> Route {
    let Some(c) = text_char(event) else {
        return Route::Legacy;
    };
    if chord {
        return Route::Kitty;
    }
    if event.shift || flags & ALL_KEYS == 0 {
        return Route::Text;
    }
    let is_keypad = event.code.starts_with("Numpad");
    let stays_text = (c.is_ascii_alphanumeric() || c.is_ascii_punctuation())
        && flags & ALTERNATE_KEYS == 0
        && !is_keypad;
    if stays_text {
        Route::Text
    } else {
        Route::Kitty
    }
}

fn plain_bytes(code: &str) -> &'static [u8] {
    match code {
        "Tab" => b"\t",
        "Backspace" => b"\x7f",
        _ => b"\r",
    }
}

fn function_number(code: &str) -> Option<u8> {
    let digits = code.strip_prefix('F')?;
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|n| (1..=24).contains(n))
}

fn text_char(event: &TerminalKeyEvent) -> Option<char> {
    let c = match event.text.as_deref() {
        Some(text) => text.chars().next()?,
        None => {
            let mut chars = event.key.chars();
            let c = chars.next()?;
            if chars.next().is_some() {
                return None;
            }
            c
        }
    };
    (!c.is_control()).then_some(c)
}

pub fn text_bytes(event: &TerminalKeyEvent) -> Option<Vec<u8>> {
    let c = text_char(event)?;
    let mut buf = [0u8; 4];
    Some(c.encode_utf8(&mut buf).as_bytes().to_vec())
}

pub fn encode(event: &TerminalKeyEvent, flags: u16) -> Option<Vec<u8>> {
    let key = key_code(event)?;
    let modifiers = modifiers_for(event);
    let mut leds = KeyboardLedStatus::default();
    if is_keypad_digit(event) {
        leds |= KeyboardLedStatus::NUM_LOCK;
    }
    let raw = phys_code_for(&event.code, flags).map(|phys| RawKeyEvent {
        key: key.clone(),
        modifiers,
        leds,
        phys_code: Some(phys),
        raw_code: 0,
        #[cfg(windows)]
        scan_code: 0,
        repeat_count: 1,
        key_is_down: true,
        handled: Handled::new(),
    });
    let key_event = KeyEvent {
        key,
        modifiers,
        leds,
        repeat_count: 1,
        key_is_down: true,
        raw,
        #[cfg(windows)]
        win32_uni_char: None,
    };
    let encoded = key_event.encode_kitty(KittyKeyboardFlags::from_bits_truncate(flags));
    (!encoded.is_empty()).then(|| encoded.into_bytes())
}

pub fn phys_code_for(code: &str, flags: u16) -> Option<PhysKeyCode> {
    if code.starts_with("Numpad") {
        if flags & ALL_KEYS == 0 {
            return None;
        }
        return match code {
            "Numpad0" => Some(PhysKeyCode::Keypad0),
            "Numpad1" => Some(PhysKeyCode::Keypad1),
            "Numpad2" => Some(PhysKeyCode::Keypad2),
            "Numpad3" => Some(PhysKeyCode::Keypad3),
            "Numpad4" => Some(PhysKeyCode::Keypad4),
            "Numpad5" => Some(PhysKeyCode::Keypad5),
            "Numpad6" => Some(PhysKeyCode::Keypad6),
            "Numpad7" => Some(PhysKeyCode::Keypad7),
            "Numpad8" => Some(PhysKeyCode::Keypad8),
            "Numpad9" => Some(PhysKeyCode::Keypad9),
            "NumpadDecimal" => Some(PhysKeyCode::KeypadDecimal),
            "NumpadDivide" => Some(PhysKeyCode::KeypadDivide),
            "NumpadMultiply" => Some(PhysKeyCode::KeypadMultiply),
            "NumpadSubtract" => Some(PhysKeyCode::KeypadSubtract),
            "NumpadAdd" => Some(PhysKeyCode::KeypadAdd),
            "NumpadEnter" => Some(PhysKeyCode::KeypadEnter),
            "NumpadEquals" => Some(PhysKeyCode::KeypadEquals),
            _ => None,
        };
    }
    if let Some(letter) = code.strip_prefix("Key") {
        return match letter {
            "A" => Some(PhysKeyCode::A),
            "B" => Some(PhysKeyCode::B),
            "C" => Some(PhysKeyCode::C),
            "D" => Some(PhysKeyCode::D),
            "E" => Some(PhysKeyCode::E),
            "F" => Some(PhysKeyCode::F),
            "G" => Some(PhysKeyCode::G),
            "H" => Some(PhysKeyCode::H),
            "I" => Some(PhysKeyCode::I),
            "J" => Some(PhysKeyCode::J),
            "K" => Some(PhysKeyCode::K),
            "L" => Some(PhysKeyCode::L),
            "M" => Some(PhysKeyCode::M),
            "N" => Some(PhysKeyCode::N),
            "O" => Some(PhysKeyCode::O),
            "P" => Some(PhysKeyCode::P),
            "Q" => Some(PhysKeyCode::Q),
            "R" => Some(PhysKeyCode::R),
            "S" => Some(PhysKeyCode::S),
            "T" => Some(PhysKeyCode::T),
            "U" => Some(PhysKeyCode::U),
            "V" => Some(PhysKeyCode::V),
            "W" => Some(PhysKeyCode::W),
            "X" => Some(PhysKeyCode::X),
            "Y" => Some(PhysKeyCode::Y),
            "Z" => Some(PhysKeyCode::Z),
            _ => None,
        };
    }
    match code.strip_prefix("Digit")? {
        "0" => Some(PhysKeyCode::K0),
        "1" => Some(PhysKeyCode::K1),
        "2" => Some(PhysKeyCode::K2),
        "3" => Some(PhysKeyCode::K3),
        "4" => Some(PhysKeyCode::K4),
        "5" => Some(PhysKeyCode::K5),
        "6" => Some(PhysKeyCode::K6),
        "7" => Some(PhysKeyCode::K7),
        "8" => Some(PhysKeyCode::K8),
        "9" => Some(PhysKeyCode::K9),
        _ => None,
    }
}

fn is_keypad_digit(event: &TerminalKeyEvent) -> bool {
    event.code.starts_with("Numpad")
        && event.code != "NumpadEnter"
        && text_char(event).is_some_and(|c| c.is_ascii_digit())
}

fn key_code(event: &TerminalKeyEvent) -> Option<KeyCode> {
    Some(match event.code.as_str() {
        "Enter" | "NumpadEnter" => KeyCode::Char('\r'),
        "Tab" => KeyCode::Char('\t'),
        "Backspace" => KeyCode::Char('\x08'),
        "Escape" => KeyCode::Char('\x1b'),
        "Delete" => KeyCode::Char('\x7f'),
        code => match function_number(code) {
            Some(n) => KeyCode::Function(n),
            None => KeyCode::Char(text_char(event)?),
        },
    })
}

fn modifiers_for(event: &TerminalKeyEvent) -> Modifiers {
    let mut mods = Modifiers::NONE;
    if event.shift {
        mods |= Modifiers::SHIFT;
    }
    if event.ctrl {
        mods |= Modifiers::CTRL;
    }
    if event.alt {
        mods |= Modifiers::ALT;
    }
    if event.meta {
        mods |= Modifiers::SUPER;
    }
    mods
}
