//! Headless end-to-end tests: run ROMs through the CPU and check the resulting frames.

use rustedbytes_bytepusher::cpu::Cpu;
use rustedbytes_bytepusher::memory::Memory;
use rustedbytes_bytepusher::screen::ScreenHandler;
use rustedbytes_bytepusher::vm::{
    MEMORY_PADDING, MEMORY_SIZE, PROGRAM_COUNTER_ADDR, SCREEN_BUFFER_SIZE, SCREEN_REGISTER_ADDR,
};

/// FNV-1a, used instead of `DefaultHasher` because its output is guaranteed to be stable.
fn fnv1a(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ byte as u64).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Runs `rom` for `frames` frames, without any input, and returns the final screen pixels.
fn run(rom: &[u8], frames: usize) -> Vec<u8> {
    let mut memory = Memory::new(MEMORY_SIZE + MEMORY_PADDING);
    memory.copy_from(0, rom);
    let mut cpu = Cpu::new();
    for _ in 0..frames {
        cpu.tick(&mut memory);
    }
    ScreenHandler::screen_pixels(&memory, SCREEN_REGISTER_ADDR).to_vec()
}

fn run_rom(name: &str, frames: usize) -> Vec<u8> {
    let path = format!("{}/roms/{name}", env!("CARGO_MANIFEST_DIR"));
    let rom = std::fs::read(&path).unwrap_or_else(|e| panic!("cannot read {path}: {e}"));
    run(&rom, frames)
}

#[test]
fn hand_written_program_draws_a_pixel() {
    // Header: program counter -> 0x000200, screen page -> 0x02 (pixels at 0x020000)
    let mut rom = vec![0u8; 0x1001];
    rom[PROGRAM_COUNTER_ADDR..PROGRAM_COUNTER_ADDR + 3].copy_from_slice(&[0x00, 0x02, 0x00]);
    rom[SCREEN_REGISTER_ADDR] = 0x02;
    rom[0x1000] = 0x2A;
    // 0x200: copy [0x001000] to [0x020000], then jump back to 0x200
    rom[0x200..0x209].copy_from_slice(&[0x00, 0x10, 0x00, 0x02, 0x00, 0x00, 0x00, 0x02, 0x00]);

    let pixels = run(&rom, 1);

    assert_eq!(pixels.len(), SCREEN_BUFFER_SIZE);
    assert_eq!(pixels[0], 0x2A);
    assert!(pixels[1..].iter().all(|&p| p == 0));
}

#[test]
fn rom_without_program_leaves_a_blank_screen() {
    assert!(run(&[], 2).iter().all(|&p| p == 0));
}

/// Frame hashes of reference ROMs, recorded from this emulator: they are a regression
/// snapshot, so a mismatch means the emulation behavior changed.
#[test]
fn rom_frames_match_reference_hashes() {
    let cases: [(&str, usize, u64); 5] = [
        ("Palette_Test.BytePusher", 1, 0x8384_606f_5df7_f92f),
        ("Nyan.BytePusher", 60, 0xc2d6_4126_c44c_1e6f),
        ("Munching_Squares.BytePusher", 60, 0x517a_d885_d681_0c25),
        ("Scrolling_Logo.BytePusher", 60, 0x9afa_3221_fff4_5ed6),
        ("Langton_Ant.BytePusher", 60, 0x3cc1_47e3_4906_b498),
    ];

    // Collect every mismatch, so a behavior change reports all the affected ROMs at once
    let mut failures = Vec::new();
    for (rom, frames, expected) in cases {
        let hash = fnv1a(&run_rom(rom, frames));
        if hash != expected {
            failures.push(format!("{rom} after {frames} frame(s): {hash:#018x}"));
        }
    }
    assert!(
        failures.is_empty(),
        "unexpected frame hashes:\n{}",
        failures.join("\n")
    );
}

#[test]
fn reference_roms_do_not_render_a_blank_screen() {
    let blank = fnv1a(&vec![0u8; SCREEN_BUFFER_SIZE]);
    for rom in [
        "Palette_Test.BytePusher",
        "Nyan.BytePusher",
        "Munching_Squares.BytePusher",
        "Scrolling_Logo.BytePusher",
        "Langton_Ant.BytePusher",
    ] {
        assert_ne!(
            fnv1a(&run_rom(rom, 60)),
            blank,
            "{rom} rendered a blank screen"
        );
    }
}
