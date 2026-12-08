use minifb::{Key, KeyRepeat, Scale, Window};
use rodio::Player;
use spin_sleep::SpinSleeper;
use std::error::Error;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::audio::{AudioConfig, AudioHandler};
use crate::cpu::Cpu;
use crate::keyboard::{KeyMap, KeyboardHandler};
use crate::memory::Memory;
use crate::screen::ScreenHandler;
use crate::state;
use crate::window::{WINDOW_TITLE, create_window};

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

pub const FRAME_RATE: u32 = 60; // default frames per second

// Emulator controls. None of them is a BytePusher keypad key.
pub const PAUSE_KEY: Key = Key::P;
pub const STEP_KEY: Key = Key::N;
pub const RESET_KEY: Key = Key::F5;
pub const SAVE_STATE_KEY: Key = Key::F6;
pub const LOAD_STATE_KEY: Key = Key::F7;
pub const FULLSCREEN_KEY: Key = Key::F11;
pub const SCREENSHOT_KEY: Key = Key::F12;
pub const MUTE_KEY: Key = Key::F8;
pub const VOLUME_UP_KEY: Key = Key::PageUp;
pub const VOLUME_DOWN_KEY: Key = Key::PageDown;

/// Volume change applied by each press of the volume keys.
pub const VOLUME_STEP: f32 = 0.1;

const WARNING_INTERVAL: Duration = Duration::from_secs(1);
const FPS_INTERVAL: Duration = Duration::from_secs(1);

/// Runtime configuration of the virtual machine.
pub struct VmConfig {
    pub frame_rate: u32,
    pub scale: Scale,
    pub fullscreen: bool,
    pub key_map: KeyMap,
    /// Initial audio volume, from 0.0 to 1.0.
    pub volume: f32,
    /// False when no audio device is playing the sink (muted or unavailable).
    pub audio_enabled: bool,
}

impl Default for VmConfig {
    fn default() -> Self {
        Self {
            frame_rate: FRAME_RATE,
            scale: Scale::X1,
            fullscreen: false,
            key_map: KeyMap::default(),
            volume: 1.0,
            audio_enabled: true,
        }
    }
}

/// VirtualMachine struct encapsulates the components of the BytePusher VM.
/// It owns the window, the audio sink, the memory and the handlers operating on them.
pub struct VirtualMachine {
    pub window: Window,
    pub sink: Player,
    pub cpu: Cpu,
    pub memory: Memory,
    pub audio_handler: AudioHandler,
    pub keyboard_handler: KeyboardHandler,
    pub screen_handler: ScreenHandler,
    frame_rate: u32,
    scale: Scale,
    fullscreen: bool,
    paused: bool,
    audio_enabled: bool,
    volume: f32,
    muted: bool,
    /// Copy of the loaded ROM, used to restart it on reset.
    rom: Vec<u8>,
    state_path: PathBuf,
}

/// Implementation of the VirtualMachine
/// This struct encapsulates the VM's components and provides methods to load ROMs and process frames.
impl VirtualMachine {
    pub fn new(window: Window, sink: Player, config: VmConfig) -> Self {
        let vm = Self {
            window,
            sink,
            cpu: Cpu::new(),
            memory: Memory::new(MEMORY_SIZE + MEMORY_PADDING),
            audio_handler: AudioHandler::new(
                AUDIO_REGISTER_ADDR,
                AudioConfig::for_frame_rate(config.frame_rate),
            ),
            keyboard_handler: KeyboardHandler::new(KEYBOARD_REGISTER_ADDR, config.key_map),
            screen_handler: ScreenHandler::new(SCREEN_REGISTER_ADDR),
            frame_rate: config.frame_rate,
            scale: config.scale,
            fullscreen: config.fullscreen,
            paused: false,
            audio_enabled: config.audio_enabled,
            volume: config.volume.clamp(0.0, 1.0),
            muted: false,
            rom: Vec::new(),
            state_path: state::state_path_for("bytepusher".as_ref()),
        };
        vm.apply_volume();
        vm
    }

    /// Set the sink volume from the current volume and mute state.
    fn apply_volume(&self) {
        self.sink
            .set_volume(if self.muted { 0.0 } else { self.volume });
    }

    /// Load a ROM file into the VM's memory.
    pub fn load_rom(&mut self, file_path: &str) -> Result<(), Box<dyn Error>> {
        let rom_data = read_rom(file_path)?;
        self.load_rom_data(file_path, rom_data);
        Ok(())
    }

    /// Load an already read (and validated) ROM into the VM's memory.
    pub fn load_rom_data(&mut self, file_path: &str, rom_data: Vec<u8>) {
        self.memory.copy_from(0, &rom_data);
        self.rom = rom_data;
        self.state_path = state::state_path_for(file_path.as_ref());
    }

    /// Restart the loaded ROM from a clean memory.
    pub fn reset(&mut self) {
        self.memory.clear();
        self.memory.copy_from(0, &self.rom);
        self.cpu = Cpu::new();
        self.flush_audio();
    }

    pub fn save_state(&self) -> Result<(), String> {
        state::save_state(&self.state_path, &self.memory)
    }

    pub fn load_state(&mut self) -> Result<(), String> {
        state::load_state(&self.state_path, &mut self.memory)?;
        self.flush_audio();
        Ok(())
    }

    /// Drop the queued audio, so sound produced before a reset or a state load does not play.
    fn flush_audio(&self) {
        // Without a playing device nothing consumes the queue, and Player::clear would block forever
        if !self.audio_enabled {
            return;
        }
        // Player::clear leaves the sink paused
        self.sink.clear();
        if !self.paused {
            self.sink.play();
        }
    }

    fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        if paused {
            self.sink.pause();
        } else {
            self.sink.play();
        }
    }

    /// Recreate the window in the other mode (windowed/fullscreen).
    fn toggle_fullscreen(&mut self) -> Result<(), Box<dyn Error>> {
        self.window = create_window(self.scale, !self.fullscreen)
            .map_err(|e| format!("cannot create window: {e}"))?;
        self.fullscreen = !self.fullscreen;
        Ok(())
    }

    fn update_title(&mut self, fps: f32) {
        self.window.set_title(&format_title(fps, self.paused));
    }

    fn audio_message(&self) -> Result<String, Box<dyn Error>> {
        if !self.audio_enabled {
            Err("audio is disabled".into())
        } else if self.muted {
            Ok("Audio muted".to_string())
        } else {
            Ok(format!("Volume {:.0}%", self.volume * 100.0))
        }
    }

    /// Process a single frame of the VM, handling input, CPU ticks, audio, and rendering.
    pub fn process_frame(&mut self) -> Result<(), Box<dyn Error>> {
        // Handle keyboard events
        self.keyboard_handler
            .handle_events(&self.window, &mut self.memory);

        // process the CPU instructions
        self.cpu.tick(&mut self.memory);

        // Append audio samples from the memory to the audio sink
        if self.audio_enabled {
            self.audio_handler.append_samples(&self.memory, &self.sink);
        }

        // Render the screen frame
        self.screen_handler
            .render_frame(&self.memory, &mut self.window)?;

        Ok(())
    }

    /// Handle the emulator controls. Returns true when a single frame must be executed while paused.
    fn handle_controls(&mut self, fps: &mut FpsCounter) -> bool {
        let pressed = |window: &Window, key| window.is_key_pressed(key, KeyRepeat::No);

        if pressed(&self.window, PAUSE_KEY) {
            self.set_paused(!self.paused);
            fps.reset(Instant::now());
            self.update_title(fps.last());
        }
        if pressed(&self.window, RESET_KEY) {
            self.reset();
            notify(Ok("ROM restarted".to_string()));
        }
        if pressed(&self.window, SAVE_STATE_KEY) {
            let path = self.state_path.display().to_string();
            notify(
                self.save_state()
                    .map(|()| format!("State saved to '{path}'"))
                    .map_err(Into::into),
            );
        }
        if pressed(&self.window, LOAD_STATE_KEY) {
            let path = self.state_path.display().to_string();
            notify(
                self.load_state()
                    .map(|()| format!("State loaded from '{path}'"))
                    .map_err(Into::into),
            );
        }
        if pressed(&self.window, FULLSCREEN_KEY) {
            let result = self.toggle_fullscreen();
            self.update_title(fps.last());
            notify(result.map(|()| {
                if self.fullscreen {
                    "Fullscreen on".to_string()
                } else {
                    "Fullscreen off".to_string()
                }
            }));
        }
        if pressed(&self.window, SCREENSHOT_KEY) {
            let result = self.screen_handler.save_screen_png(&self.memory);
            notify(result.map(|name| format!("Screenshot saved to '{name}'")));
        }
        if pressed(&self.window, MUTE_KEY) {
            self.muted = !self.muted;
            self.apply_volume();
            notify(self.audio_message());
        }
        for (key, delta) in [
            (VOLUME_UP_KEY, VOLUME_STEP),
            (VOLUME_DOWN_KEY, -VOLUME_STEP),
        ] {
            if pressed(&self.window, key) {
                self.volume = adjust_volume(self.volume, delta);
                self.muted = false;
                self.apply_volume();
                notify(self.audio_message());
            }
        }

        self.paused && pressed(&self.window, STEP_KEY)
    }

    pub fn run(&mut self) -> Result<(), Box<dyn Error>> {
        let frame_duration = Duration::from_secs_f64(1.0 / self.frame_rate as f64);
        let sleeper = SpinSleeper::default();
        let mut next_frame = Instant::now() + frame_duration;
        let mut last_warning: Option<Instant> = None;
        let mut fps = FpsCounter::new(Instant::now());
        // Main loop for the VM
        while self.window.is_open() && !self.window.is_key_down(Key::Escape) {
            let step = self.handle_controls(&mut fps);

            if !self.paused || step {
                self.process_frame()?;
                fps.record_frame();
            } else {
                // Keep the window responsive and showing the current frame
                self.screen_handler
                    .render_frame(&self.memory, &mut self.window)?;
            }

            let now = Instant::now();
            if let Some(value) = fps.poll(now)
                && !self.paused
            {
                self.update_title(value);
            }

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

/// Prints the outcome of a user action without interrupting the emulation.
fn notify(result: Result<String, Box<dyn Error>>) {
    match result {
        Ok(message) => println!("{message}"),
        Err(e) => eprintln!("Error: {e}"),
    }
}

/// Window title shown while running, with the measured frame rate.
pub fn format_title(fps: f32, paused: bool) -> String {
    if paused {
        format!("{WINDOW_TITLE} - PAUSED")
    } else {
        format!("{WINDOW_TITLE} - {fps:.1} fps")
    }
}

/// Measures the number of frames executed per second.
pub struct FpsCounter {
    window_start: Instant,
    frames: u32,
    last: f32,
}

impl FpsCounter {
    pub fn new(now: Instant) -> Self {
        Self {
            window_start: now,
            frames: 0,
            last: 0.0,
        }
    }

    pub fn record_frame(&mut self) {
        self.frames += 1;
    }

    /// Restart the measurement window.
    pub fn reset(&mut self, now: Instant) {
        self.window_start = now;
        self.frames = 0;
    }

    /// Last measured value.
    pub fn last(&self) -> f32 {
        self.last
    }

    /// Returns the frame rate once per measurement interval.
    pub fn poll(&mut self, now: Instant) -> Option<f32> {
        let elapsed = now.duration_since(self.window_start);
        if elapsed < FPS_INTERVAL {
            return None;
        }
        self.last = self.frames as f32 / elapsed.as_secs_f32();
        self.reset(now);
        Some(self.last)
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

/// Reads a ROM file and checks that it fits in memory.
pub fn read_rom(file_path: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let rom_data =
        std::fs::read(file_path).map_err(|e| format!("cannot read ROM '{file_path}': {e}"))?;
    validate_rom_size(rom_data.len())?;
    Ok(rom_data)
}

/// Returns the volume moved by `delta`, kept within 0.0..=1.0 and rounded to 1%.
pub fn adjust_volume(volume: f32, delta: f32) -> f32 {
    ((volume + delta).clamp(0.0, 1.0) * 100.0).round() / 100.0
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
    fn fps_counter_reports_once_per_interval() {
        let start = Instant::now();
        let mut fps = FpsCounter::new(start);
        for _ in 0..30 {
            fps.record_frame();
        }
        assert_eq!(fps.poll(start + Duration::from_millis(500)), None);
        for _ in 0..30 {
            fps.record_frame();
        }
        let value = fps.poll(start + Duration::from_secs(1)).unwrap();
        assert!((value - 60.0).abs() < 0.01, "{value}");
        assert_eq!(fps.last(), value);
        // A new window starts after each report
        assert_eq!(fps.poll(start + Duration::from_millis(1500)), None);
    }

    #[test]
    fn title_shows_fps_or_pause() {
        assert!(format_title(59.96, false).ends_with("60.0 fps"));
        assert!(format_title(60.0, true).ends_with("PAUSED"));
    }

    #[test]
    fn volume_adjustment_is_clamped() {
        assert_eq!(adjust_volume(0.5, VOLUME_STEP), 0.6);
        assert_eq!(adjust_volume(0.95, VOLUME_STEP), 1.0);
        assert_eq!(adjust_volume(0.05, -VOLUME_STEP), 0.0);
        // Repeated steps do not accumulate floating point error
        let volume = (0..7).fold(0.0, |v, _| adjust_volume(v, VOLUME_STEP));
        assert_eq!(volume, 0.7);
    }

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
