use minifb::{Key, Window};
use std::cell::RefCell;
use std::rc::Rc;

use crate::memory::Memory;

/// Mapping between host keys and BytePusher keypad values (bit position in the keyboard register).
pub const KEY_MAP: [(Key, u8); 16] = [
    (Key::Key1, 0x1),
    (Key::Key2, 0x2),
    (Key::Key3, 0x3),
    (Key::Key4, 0xC),
    (Key::Q, 0x4),
    (Key::W, 0x5),
    (Key::E, 0x6),
    (Key::R, 0xD),
    (Key::A, 0x7),
    (Key::S, 0x8),
    (Key::D, 0x9),
    (Key::F, 0xE),
    (Key::Z, 0xA),
    (Key::X, 0x0),
    (Key::C, 0xB),
    (Key::V, 0xF),
];

pub struct KeyboardHandler {
    memory_register_addr: usize,
    memory: Rc<RefCell<Memory>>,
    window: Rc<RefCell<Window>>,
}

impl KeyboardHandler {
    pub fn new(
        memory_register_addr: usize,
        window: Rc<RefCell<Window>>,
        memory: Rc<RefCell<Memory>>,
    ) -> Self {
        Self {
            memory,
            memory_register_addr,
            window,
        }
    }

    /// Samples the current state of the keys, so a key can never remain stuck
    /// if its release event is lost (e.g. when the window loses focus).
    pub fn handle_events(&mut self) {
        let keyboard_state = {
            let window = self.window.borrow();
            Self::keyboard_state(|key| window.is_key_down(key))
        };

        self.memory
            .borrow_mut()
            .write_16_bits(self.memory_register_addr, keyboard_state);
    }

    /// Builds the 16-bit keyboard register from a key-down predicate.
    pub fn keyboard_state(is_key_down: impl Fn(Key) -> bool) -> u16 {
        KEY_MAP
            .iter()
            .filter(|&&(key, _)| is_key_down(key))
            .fold(0, |state, &(_, hex)| state | (1 << hex))
    }

    pub fn key_to_hex(key: Key) -> Option<u8> {
        KEY_MAP
            .iter()
            .find(|&&(mapped, _)| mapped == key)
            .map(|&(_, hex)| hex)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_keypad_value_is_mapped_once() {
        let mut values: Vec<u8> = KEY_MAP.iter().map(|&(_, hex)| hex).collect();
        values.sort_unstable();
        assert_eq!(values, (0..16).collect::<Vec<u8>>());
    }

    #[test]
    fn key_to_hex_maps_keypad_layout() {
        assert_eq!(KeyboardHandler::key_to_hex(Key::X), Some(0x0));
        assert_eq!(KeyboardHandler::key_to_hex(Key::Key4), Some(0xC));
        assert_eq!(KeyboardHandler::key_to_hex(Key::V), Some(0xF));
        assert_eq!(KeyboardHandler::key_to_hex(Key::F12), None);
    }

    #[test]
    fn keyboard_state_reflects_pressed_keys_only() {
        assert_eq!(KeyboardHandler::keyboard_state(|_| false), 0);
        assert_eq!(KeyboardHandler::keyboard_state(|_| true), 0xFFFF);
        let state = KeyboardHandler::keyboard_state(|k| k == Key::Key1 || k == Key::V);
        assert_eq!(state, (1 << 0x1) | (1 << 0xF));
    }
}
