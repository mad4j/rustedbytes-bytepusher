use clap::{Parser, ValueEnum};
use minifb::Scale;
use rodio::{DeviceSinkBuilder, Player};

use std::path::PathBuf;

use rustedbytes_bytepusher::keyboard::KeyMap;
use rustedbytes_bytepusher::vm::{self, FRAME_RATE, VmConfig};
use rustedbytes_bytepusher::window::create_window;

/// Window scaling factors supported by the CLI
#[derive(Clone, Copy, Debug, ValueEnum)]
enum ScaleArg {
    #[value(name = "1")]
    X1,
    #[value(name = "2")]
    X2,
    #[value(name = "4")]
    X4,
    #[value(name = "8")]
    X8,
}

impl From<ScaleArg> for Scale {
    fn from(scale: ScaleArg) -> Self {
        match scale {
            ScaleArg::X1 => Scale::X1,
            ScaleArg::X2 => Scale::X2,
            ScaleArg::X4 => Scale::X4,
            ScaleArg::X8 => Scale::X8,
        }
    }
}

/// Command-line arguments for the BytePusher VM
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// File path of ROM BytePusher
    rom: String,
    /// Window scaling factor
    #[arg(long, value_enum, default_value = "1")]
    scale: ScaleArg,
    /// Disable audio output
    #[arg(long)]
    mute: bool,
    /// Audio volume, from 0.0 (silent) to 1.0 (full)
    #[arg(long, default_value_t = 1.0, value_parser = parse_volume)]
    volume: f32,
    /// Emulation speed in frames per second (audio pitch follows)
    #[arg(long, default_value_t = FRAME_RATE, value_parser = clap::value_parser!(u32).range(1..=240))]
    fps: u32,
    /// Start in fullscreen mode (toggle with F11)
    #[arg(long)]
    fullscreen: bool,
    /// Keypad configuration file, with lines like "5 = Up"
    #[arg(long, value_name = "FILE")]
    keymap: Option<PathBuf>,
}

fn parse_volume(value: &str) -> Result<f32, String> {
    let volume: f32 = value
        .parse()
        .map_err(|_| format!("'{value}' is not a valid number"))?;
    if (0.0..=1.0).contains(&volume) {
        Ok(volume)
    } else {
        Err(format!("{volume} is out of range (0.0 - 1.0)"))
    }
}

/// Audio output whose backend (device stream or idle queue) must outlive the player.
struct Audio {
    sink: Player,
    /// True when a device is actually playing the sink.
    enabled: bool,
    _backend: Box<dyn std::any::Any>,
}

/// Opens the default audio device; falls back to a silent sink when muted or unavailable.
fn open_audio(args: &Args) -> Audio {
    let silent = || {
        let (sink, queue) = Player::new();
        Audio {
            sink,
            enabled: false,
            _backend: Box::new(queue),
        }
    };

    if args.mute {
        return silent();
    }

    match DeviceSinkBuilder::open_default_sink() {
        Ok(mut device) => {
            // The device is kept for the whole run: do not print anything when it is closed
            device.log_on_drop(false);
            Audio {
                sink: Player::connect_new(device.mixer()),
                enabled: true,
                _backend: Box::new(device),
            }
        }
        Err(e) => {
            eprintln!("Warning: no audio output available ({e}); audio disabled.");
            silent()
        }
    }
}

fn load_key_map(path: Option<&PathBuf>) -> Result<KeyMap, String> {
    let Some(path) = path else {
        return Ok(KeyMap::default());
    };
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read keymap '{}': {e}", path.display()))?;
    KeyMap::parse(&text).map_err(|e| format!("invalid keymap '{}': {e}", path.display()))
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();

    let key_map = load_key_map(args.keymap.as_ref())?;
    // Fail on a bad ROM before opening the window and the audio device
    let rom = vm::read_rom(&args.rom)?;

    let scale = Scale::from(args.scale);
    let window =
        create_window(scale, args.fullscreen).map_err(|e| format!("cannot create window: {e}"))?;

    let audio = open_audio(&args);

    let config = VmConfig {
        frame_rate: args.fps,
        scale,
        fullscreen: args.fullscreen,
        key_map,
        audio_enabled: audio.enabled,
        volume: args.volume,
    };
    let mut vm = vm::VirtualMachine::new(window, audio.sink, config);

    vm.load_rom_data(&args.rom, rom);
    vm.run()?;

    Ok(())
}

/// Main function to run the BytePusher VM
fn main() {
    if let Err(e) = run() {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_must_be_between_zero_and_one() {
        assert_eq!(parse_volume("0"), Ok(0.0));
        assert_eq!(parse_volume("0.5"), Ok(0.5));
        assert_eq!(parse_volume("1"), Ok(1.0));
        assert!(parse_volume("1.5").is_err());
        assert!(parse_volume("-0.1").is_err());
        assert!(parse_volume("loud").is_err());
    }

    #[test]
    fn cli_accepts_supported_scales_only() {
        assert!(Args::try_parse_from(["bp", "rom", "--scale", "8"]).is_ok());
        assert!(Args::try_parse_from(["bp", "rom", "--scale", "3"]).is_err());
        assert!(Args::try_parse_from(["bp", "rom", "--fps", "0"]).is_err());
    }
}
