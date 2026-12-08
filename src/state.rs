use std::path::{Path, PathBuf};

use crate::memory::Memory;
use crate::vm::MEMORY_SIZE;

/// Extension of the save-state files.
pub const STATE_EXTENSION: &str = "state";

/// Marks a compressed save state; the LZ4 block of the memory follows.
const MAGIC: &[u8; 4] = b"BPS1";

/// Save-state file for a ROM: `<rom name>.state` in the current directory.
pub fn state_path_for(rom_path: &Path) -> PathBuf {
    let stem = rom_path
        .file_stem()
        .map(|s| s.to_os_string())
        .unwrap_or_else(|| "bytepusher".into());
    PathBuf::from(stem).with_extension(STATE_EXTENSION)
}

/// Writes the whole addressable memory (which is the entire VM state) to `path`, compressed.
pub fn save_state(path: &Path, memory: &Memory) -> Result<(), String> {
    std::fs::write(path, encode(&memory[0..MEMORY_SIZE]))
        .map_err(|e| format!("cannot write state '{}': {e}", path.display()))
}

/// Restores the memory from a file produced by [`save_state`].
/// Uncompressed states written by older versions are still accepted.
pub fn load_state(path: &Path, memory: &mut Memory) -> Result<(), String> {
    let file =
        std::fs::read(path).map_err(|e| format!("cannot read state '{}': {e}", path.display()))?;
    let data = decode(file).map_err(|e| format!("invalid state '{}': {e}", path.display()))?;
    memory.clear();
    memory.copy_from(0, &data);
    Ok(())
}

fn encode(memory: &[u8]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.extend(lz4_flex::block::compress(memory));
    out
}

/// Returns the `MEMORY_SIZE` bytes of memory stored in a state file.
fn decode(file: Vec<u8>) -> Result<Vec<u8>, String> {
    let data = match file.strip_prefix(MAGIC) {
        Some(compressed) => lz4_flex::block::decompress(compressed, MEMORY_SIZE)
            .map_err(|e| format!("corrupted data ({e})"))?,
        None => file,
    };
    if data.len() != MEMORY_SIZE {
        return Err(format!(
            "expected {MEMORY_SIZE} bytes, found {}",
            data.len()
        ));
    }
    Ok(data)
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
    fn saved_state_is_compressed() {
        let path = temp_file("compressed.state");
        let mut mem = Memory::new(MEMORY_SIZE + MEMORY_PADDING);
        mem[0x200] = 1;
        save_state(&path, &mem).unwrap();
        let size = std::fs::metadata(&path).unwrap().len();
        std::fs::remove_file(&path).unwrap();

        assert!(size < 1024 * 1024, "{size}");
    }

    #[test]
    fn legacy_uncompressed_state_still_loads() {
        let path = temp_file("legacy.state");
        let mut raw = vec![0u8; MEMORY_SIZE];
        raw[0x10] = 0x77;
        std::fs::write(&path, &raw).unwrap();
        let mut mem = Memory::new(MEMORY_SIZE + MEMORY_PADDING);
        load_state(&path, &mut mem).unwrap();
        std::fs::remove_file(&path).unwrap();

        assert_eq!(mem[0x10], 0x77);
    }

    #[test]
    fn corrupted_compressed_state_is_rejected() {
        let path = temp_file("corrupt.state");
        std::fs::write(&path, [MAGIC.as_slice(), &[0xFF, 0xFF, 0xFF]].concat()).unwrap();
        let mut mem = Memory::new(MEMORY_SIZE + MEMORY_PADDING);
        assert!(load_state(&path, &mut mem).is_err());
        std::fs::remove_file(&path).unwrap();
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
