use minifb::{Key, Window};

use crate::memory::Memory;
use crate::vm::{PAUSE_KEY, STEP_KEY};

/// Keys used by the emulator controls: they cannot be assigned to the keypad.
const RESERVED_KEYS: [Key; 2] = [PAUSE_KEY, STEP_KEY];

const LETTERS: [Key; 26] = [
    Key::A,
    Key::B,
    Key::C,
    Key::D,
    Key::E,
    Key::F,
    Key::G,
    Key::H,
    Key::I,
    Key::J,
    Key::K,
    Key::L,
    Key::M,
    Key::N,
    Key::O,
    Key::P,
    Key::Q,
    Key::R,
    Key::S,
    Key::T,
    Key::U,
    Key::V,
    Key::W,
    Key::X,
    Key::Y,
    Key::Z,
];

const DIGITS: [Key; 10] = [
    Key::Key0,
    Key::Key1,
    Key::Key2,
    Key::Key3,
    Key::Key4,
    Key::Key5,
    Key::Key6,
    Key::Key7,
    Key::Key8,
    Key::Key9,
];

const NUMPAD: [Key; 10] = [
    Key::NumPad0,
    Key::NumPad1,
    Key::NumPad2,
    Key::NumPad3,
    Key::NumPad4,
    Key::NumPad5,
    Key::NumPad6,
    Key::NumPad7,
    Key::NumPad8,
    Key::NumPad9,
];

/// Mapping between the 16 BytePusher keypad values (bit positions of the keyboard register)
/// and host keys.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyMap {
    /// Host key for each keypad value, indexed by the keypad value.
    keys: [Key; 16],
}

impl Default for KeyMap {
    /// Standard layout: the 4x4 block `1234 / QWER / ASDF / ZXCV`.
    fn default() -> Self {
        Self {
            keys: [
                Key::X,    // 0
                Key::Key1, // 1
                Key::Key2, // 2
                Key::Key3, // 3
                Key::Q,    // 4
                Key::W,    // 5
                Key::E,    // 6
                Key::A,    // 7
                Key::S,    // 8
                Key::D,    // 9
                Key::Z,    // A
                Key::C,    // B
                Key::Key4, // C
                Key::R,    // D
                Key::F,    // E
                Key::V,    // F
            ],
        }
    }
}

impl KeyMap {
    /// Parses a configuration file overriding the default layout.
    ///
    /// Each line has the form `<keypad value> = <key>`, e.g. `5 = Up`. The keypad value is
    /// a hexadecimal digit (`0`-`F`, optionally prefixed by `0x`); the key is a letter, a digit,
    /// `NumPad0`-`NumPad9`, `Up`, `Down`, `Left`, `Right`, `Space`, `Enter` or `Tab`.
    /// Empty lines and text after `#` are ignored.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut map = Self::default();

        for (index, raw) in text.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let at = |msg: String| format!("line {}: {msg}", index + 1);

            let (hex, key_name) = line
                .split_once('=')
                .ok_or_else(|| at(format!("expected '<keypad value> = <key>', found '{line}'")))?;
            let (hex, key_name) = (hex.trim(), key_name.trim());
            let hex = parse_keypad_value(hex)
                .ok_or_else(|| at(format!("invalid keypad value '{hex}' (use 0-F)")))?;
            let key = parse_key(key_name).ok_or_else(|| at(format!("unknown key '{key_name}'")))?;
            if RESERVED_KEYS.contains(&key) {
                return Err(at(format!(
                    "key '{key_name}' is reserved for the emulator controls"
                )));
            }
            map.keys[hex as usize] = key;
        }

        map.validate()?;
        Ok(map)
    }

    /// Ensures a host key is not assigned to more than one keypad value.
    fn validate(&self) -> Result<(), String> {
        for (a, key) in self.keys.iter().enumerate() {
            if let Some(b) = self.keys[a + 1..].iter().position(|k| k == key) {
                return Err(format!(
                    "the same key is assigned to keypad values {a:X} and {:X}",
                    a + 1 + b
                ));
            }
        }
        Ok(())
    }

    /// Builds the 16-bit keyboard register from a key-down predicate.
    pub fn keyboard_state(&self, is_key_down: impl Fn(Key) -> bool) -> u16 {
        self.keys
            .iter()
            .enumerate()
            .filter(|&(_, &key)| is_key_down(key))
            .fold(0, |state, (hex, _)| state | (1 << hex))
    }

    pub fn key_to_hex(&self, key: Key) -> Option<u8> {
        self.keys
            .iter()
            .position(|&k| k == key)
            .map(|hex| hex as u8)
    }
}

fn parse_keypad_value(text: &str) -> Option<u8> {
    let digits = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .unwrap_or(text);
    if digits.len() != 1 {
        return None;
    }
    u8::from_str_radix(digits, 16).ok()
}

fn parse_key(name: &str) -> Option<Key> {
    let lower = name.to_ascii_lowercase();
    if let [c] = lower.as_bytes() {
        match c {
            b'a'..=b'z' => return Some(LETTERS[(c - b'a') as usize]),
            b'0'..=b'9' => return Some(DIGITS[(c - b'0') as usize]),
            _ => {}
        }
    }
    if let Some(digit) = lower
        .strip_prefix("numpad")
        .and_then(|d| d.parse::<usize>().ok())
    {
        return NUMPAD.get(digit).copied();
    }
    match lower.as_str() {
        "up" => Some(Key::Up),
        "down" => Some(Key::Down),
        "left" => Some(Key::Left),
        "right" => Some(Key::Right),
        "space" => Some(Key::Space),
        "enter" => Some(Key::Enter),
        "tab" => Some(Key::Tab),
        _ => None,
    }
}

pub struct KeyboardHandler {
    memory_register_addr: usize,
    key_map: KeyMap,
}

impl KeyboardHandler {
    pub fn new(memory_register_addr: usize, key_map: KeyMap) -> Self {
        Self {
            memory_register_addr,
            key_map,
        }
    }

    /// Samples the current state of the keys, so a key can never remain stuck
    /// if its release event is lost (e.g. when the window loses focus).
    pub fn handle_events(&self, window: &Window, memory: &mut Memory) {
        let keyboard_state = self.key_map.keyboard_state(|key| window.is_key_down(key));
        memory.write_16_bits(self.memory_register_addr, keyboard_state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_layout_maps_keypad() {
        let map = KeyMap::default();
        assert_eq!(map.key_to_hex(Key::X), Some(0x0));
        assert_eq!(map.key_to_hex(Key::Key4), Some(0xC));
        assert_eq!(map.key_to_hex(Key::V), Some(0xF));
        assert_eq!(map.key_to_hex(Key::F12), None);
        assert!(map.validate().is_ok());
    }

    #[test]
    fn keyboard_state_reflects_pressed_keys_only() {
        let map = KeyMap::default();
        assert_eq!(map.keyboard_state(|_| false), 0);
        let state = map.keyboard_state(|k| k == Key::Key1 || k == Key::V);
        assert_eq!(state, (1 << 0x1) | (1 << 0xF));
    }

    #[test]
    fn config_overrides_default_layout() {
        let map = KeyMap::parse("# arrows\n0 = Up # comment\n0x1 = Down\n\n7 = left\n").unwrap();
        assert_eq!(map.key_to_hex(Key::Up), Some(0x0));
        assert_eq!(map.key_to_hex(Key::Down), Some(0x1));
        assert_eq!(map.key_to_hex(Key::Left), Some(0x7));
        // Untouched entries keep the default
        assert_eq!(map.key_to_hex(Key::W), Some(0x5));
        // Replaced keys are no longer mapped
        assert_eq!(map.key_to_hex(Key::X), None);
    }

    #[test]
    fn config_errors_report_line_numbers() {
        let err = KeyMap::parse("0 = Up\nG = Down").unwrap_err();
        assert!(err.starts_with("line 2:"), "{err}");
        assert!(KeyMap::parse("0 Up").unwrap_err().contains("line 1"));
        assert!(
            KeyMap::parse("0 = Banana")
                .unwrap_err()
                .contains("unknown key")
        );
        assert!(KeyMap::parse("10 = Up").is_err());
    }

    #[test]
    fn config_rejects_reserved_and_duplicate_keys() {
        assert!(KeyMap::parse("0 = P").unwrap_err().contains("reserved"));
        assert!(KeyMap::parse("0 = N").unwrap_err().contains("reserved"));
        // Q is already assigned to keypad value 4
        assert!(KeyMap::parse("0 = Q").unwrap_err().contains("same key"));
    }

    #[test]
    fn key_names_are_case_insensitive() {
        assert_eq!(parse_key("W"), Some(Key::W));
        assert_eq!(parse_key("w"), Some(Key::W));
        assert_eq!(parse_key("7"), Some(Key::Key7));
        assert_eq!(parse_key("NumPad3"), Some(Key::NumPad3));
        assert_eq!(parse_key("numpad10"), None);
        assert_eq!(parse_key("SPACE"), Some(Key::Space));
    }
}
