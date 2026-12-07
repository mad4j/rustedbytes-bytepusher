use std::path::{Path, PathBuf};

use crate::memory::Memory;
use crate::vm::MEMORY_SIZE;

/// Extension of the save-state files.
pub const STATE_EXTENSION: &str = "state";

/// Save-state file for a ROM: `<rom name>.state` in the current directory.
pub fn state_path_for(rom_path: &Path) -> PathBuf {
    let stem = rom_path
        .file_stem()
        .map(|s| s.to_os_string())
        .unwrap_or_else(|| "bytepusher".into());
    PathBuf::from(stem).with_extension(STATE_EXTENSION)
}

/// Writes the whole addressable memory (which is the entire VM state) to `path`.
pub fn save_state(path: &Path, memory: &Memory) -> Result<(), String> {
    std::fs::write(path, &memory[0..MEMORY_SIZE])
        .map_err(|e| format!("cannot write state '{}': {e}", path.display()))
}

/// Restores the memory from a file produced by [`save_state`].
pub fn load_state(path: &Path, memory: &mut Memory) -> Result<(), String> {
    let data =
        std::fs::read(path).map_err(|e| format!("cannot read state '{}': {e}", path.display()))?;
    if data.len() != MEMORY_SIZE {
        return Err(format!(
            "invalid state '{}': expected {MEMORY_SIZE} bytes, found {}",
            path.display(),
            data.len()
        ));
    }
    memory.clear();
    memory.copy_from(0, &data);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::MEMORY_PADDING;

    fn temp_file(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("rustedbytes-{}-{name}", std::process::id()))
    }

    #[test]
    fn state_path_uses_rom_name() {
        assert_eq!(
            state_path_for(Path::new("roms/Snake.BytePusher")),
            PathBuf::from("Snake.state")
        );
    }

    #[test]
    fn state_round_trip_restores_memory() {
        let path = temp_file("roundtrip.state");
        let mut original = Memory::new(MEMORY_SIZE + MEMORY_PADDING);
        original[0x1234] = 0xAB;
        original[MEMORY_SIZE - 1] = 0xCD;
        save_state(&path, &original).unwrap();

        let mut restored = Memory::new(MEMORY_SIZE + MEMORY_PADDING);
        restored[0x42] = 0xFF; // must be overwritten
        load_state(&path, &mut restored).unwrap();
        std::fs::remove_file(&path).unwrap();

        assert_eq!(restored[0x1234], 0xAB);
        assert_eq!(restored[MEMORY_SIZE - 1], 0xCD);
        assert_eq!(restored[0x42], 0);
    }

    #[test]
    fn load_rejects_wrong_size_and_missing_files() {
        let path = temp_file("short.state");
        std::fs::write(&path, [1u8, 2, 3]).unwrap();
        let mut mem = Memory::new(MEMORY_SIZE + MEMORY_PADDING);
        assert!(load_state(&path, &mut mem).is_err());
        std::fs::remove_file(&path).unwrap();

        assert!(load_state(&temp_file("missing.state"), &mut mem).is_err());
    }
}
