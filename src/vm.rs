use minifb::Window;
use rodio::Sink;
use spin_sleep::SpinSleeper;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::audio::AudioHandler;
use crate::cpu::Cpu;
use crate::keyboard::KeyboardHandler;
use crate::memory::Memory;
use crate::screen::ScreenHandler;

pub const MEMORY_SIZE: usize = 16 * 1024 * 1024; // 16 MiB of memory
/// Extra bytes after the addressable space, so an instruction located at the very
/// end of memory can still be fetched (24-bit addresses + 3 operands = 9 bytes).
pub const MEMORY_PADDING: usize = 8;

pub const SCREEN_WIDTH: usize = 256;
pub const SCREEN_HEIGHT: usize = 256;
pub const SCREEN_BUFFER_SIZE: usize = SCREEN_WIDTH * SCREEN_HEIGHT;

pub const AUDIO_BUFFER_SIZE: usize = 256;
pub const AUDIO_SAMPLES_PER_SECOND: u32 = 15360; // 256 * 60

pub const KEYBOARD_REGISTER_ADDR: usize = 0x000000;
pub const PROGRAM_COUNTER_ADDR: usize = 0x000002;
pub const SCREEN_REGISTER_ADDR: usize = 0x000005;
pub const AUDIO_REGISTER_ADDR: usize = 0x000006;

pub const FRAME_RATE: u32 = 60; // 60 frames per second

/// Key used to save a screenshot (the letter keys are reserved for the BytePusher keypad).
pub const SCREENSHOT_KEY: minifb::Key = minifb::Key::F12;

const WARNING_INTERVAL: Duration = Duration::from_secs(1);

/// VirtualMachine struct encapsulates the components of the BytePusher VM.
/// It includes the CPU, memory, audio handler, keyboard handler, and screen handler.
pub struct VirtualMachine {
    pub _window: Rc<RefCell<Window>>,
    pub _sink: Rc<RefCell<Sink>>,
    pub cpu: Cpu,
    pub memory: Rc<RefCell<Memory>>,
    pub audio_handler: AudioHandler,
    pub keyboard_handler: KeyboardHandler,
    pub screen_handler: ScreenHandler,
}

/// Implementation of the VirtualMachine
/// This struct encapsulates the VM's components and provides methods to load ROMs and process frames.
/// It includes the CPU, memory, audio handler, keyboard handler, and screen handler.
impl VirtualMachine {
    pub fn new(window: Rc<RefCell<Window>>, sink: Rc<RefCell<Sink>>) -> Self {
        // Initialize the memory with a size of MEMORY_SIZE
        let memory = Rc::new(RefCell::new(Memory::new(MEMORY_SIZE + MEMORY_PADDING)));

        // Initialize the CPU with the memory
        let cpu = Cpu::new(Rc::clone(&memory));

        // Initialize the audio handler with the memory and sink
        let audio_handler =
            AudioHandler::new(AUDIO_REGISTER_ADDR, Rc::clone(&memory), Rc::clone(&sink));

        // Initialize the keyboard handler with the memory and window
        let keyboard_handler = KeyboardHandler::new(
            KEYBOARD_REGISTER_ADDR,
            Rc::clone(&window),
            Rc::clone(&memory),
        );

        // Initialize the screen handler with the memory and window
        let screen_handler =
            ScreenHandler::new(SCREEN_REGISTER_ADDR, Rc::clone(&memory), Rc::clone(&window));

        // Return the new VirtualMachine instance
        Self {
            _window: window,
            _sink: sink,
            cpu,
            memory,
            audio_handler,
            keyboard_handler,
            screen_handler,
        }
    }

    /// Load a ROM file into the VM's memory.
    pub fn load_rom(&mut self, file_path: &str) -> Result<(), Box<dyn std::error::Error>> {
        let rom_data = std::fs::read(file_path)?;
        validate_rom_size(rom_data.len())?;
        self.memory.borrow_mut().copy_from(0, &rom_data);
        Ok(())
    }

    /// Process a single frame of the VM, handling input, CPU ticks, audio, and rendering.
    pub fn process_frame(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        // Handle keyboard events
        self.keyboard_handler.handle_events();

        // process the CPU instructions
        self.cpu.tick();

        // Append audio samples from the memory to the audio sink
        self.audio_handler.append_samples();

        // Render the screen frame
        self.screen_handler.render_frame()?;

        Ok(())
    }

    pub fn run(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let frame_duration = Duration::from_secs_f64(1.0 / FRAME_RATE as f64);
        let sleeper = SpinSleeper::default();
        let mut next_frame = Instant::now() + frame_duration;
        let mut last_warning: Option<Instant> = None;
        let mut screenshot_index = 1;
        // Main loop for the VM
        while self._window.borrow().is_open()
            && !self._window.borrow().is_key_down(minifb::Key::Escape)
        {
            self.process_frame()?;
            // Save a screenshot when the screenshot key is pressed
            if self
                ._window
                .borrow()
                .is_key_pressed(SCREENSHOT_KEY, minifb::KeyRepeat::No)
            {
                self.screen_handler.save_screen_png(screenshot_index)?;
                screenshot_index += 1;
            }
            let now = Instant::now();
            match schedule_next_frame(next_frame, now, frame_duration) {
                FrameSchedule::OnTime { next } => {
                    sleeper.sleep(next_frame - now);
                    next_frame = next;
                }
                FrameSchedule::Late { next, lateness } => {
                    // Warn at most once per second to avoid flooding stderr
                    if last_warning.is_none_or(|t| now.duration_since(t) >= WARNING_INTERVAL) {
                        eprintln!("Frame took too long: {:.02?}", frame_duration + lateness);
                        last_warning = Some(now);
                    }
                    next_frame = next;
                }
            }
        }
        Ok(())
    }
}

/// Outcome of the frame pacing computation.
#[derive(Debug, PartialEq, Eq)]
pub enum FrameSchedule {
    /// The frame finished before its deadline: sleep until it, then use `next` as the new deadline.
    OnTime { next: Instant },
    /// The frame missed its deadline: resynchronize on `now` instead of trying to catch up.
    Late { next: Instant, lateness: Duration },
}

/// Computes the deadline of the next frame given the current one and the time at which it ended.
pub fn schedule_next_frame(
    next_frame: Instant,
    now: Instant,
    frame_duration: Duration,
) -> FrameSchedule {
    if now < next_frame {
        FrameSchedule::OnTime {
            next: next_frame + frame_duration,
        }
    } else {
        FrameSchedule::Late {
            next: now + frame_duration,
            lateness: now - next_frame,
        }
    }
}

/// Ensures the ROM fits in the addressable memory.
pub fn validate_rom_size(len: usize) -> Result<(), String> {
    if len > MEMORY_SIZE {
        Err(format!(
            "ROM is too large: {len} bytes (maximum is {MEMORY_SIZE} bytes)"
        ))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rom_size_limit() {
        assert!(validate_rom_size(0).is_ok());
        assert!(validate_rom_size(MEMORY_SIZE).is_ok());
        assert!(validate_rom_size(MEMORY_SIZE + 1).is_err());
    }

    #[test]
    fn frame_on_time_keeps_cadence() {
        let start = Instant::now();
        let d = Duration::from_millis(16);
        let next = start + d;
        assert_eq!(
            schedule_next_frame(next, start, d),
            FrameSchedule::OnTime { next: next + d }
        );
    }

    #[test]
    fn late_frame_resynchronizes() {
        let start = Instant::now();
        let d = Duration::from_millis(16);
        let now = start + Duration::from_millis(100);
        assert_eq!(
            schedule_next_frame(start + d, now, d),
            FrameSchedule::Late {
                next: now + d,
                lateness: Duration::from_millis(84)
            }
        );
    }
}
