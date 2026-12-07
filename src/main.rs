use clap::{Parser, ValueEnum};
use minifb::{Scale, Window, WindowOptions};
use rodio::{OutputStream, Sink};

use rustedbytes_bytepusher::vm::{self, FRAME_RATE, SCREEN_HEIGHT, SCREEN_WIDTH};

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

/// Sets the window icon from the icon resource embedded in the executable (ID 1).
#[cfg(windows)]
fn set_window_icon(window: &Window) {
    use winapi::shared::minwindef::{LPARAM, WPARAM};
    use winapi::um::libloaderapi::GetModuleHandleW;
    use winapi::um::winuser::{
        GetSystemMetrics, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW, SM_CXICON,
        SM_CXSMICON, SM_CYICON, SM_CYSMICON, SendMessageW, WM_SETICON,
    };

    unsafe {
        let hinstance = GetModuleHandleW(std::ptr::null());
        let hwnd = window.get_window_handle() as winapi::shared::windef::HWND;
        // MAKEINTRESOURCE(1)
        let resource = std::ptr::without_provenance::<u16>(1);

        for (kind, cx, cy) in [
            (ICON_SMALL, SM_CXSMICON, SM_CYSMICON),
            (ICON_BIG, SM_CXICON, SM_CYICON),
        ] {
            let icon = LoadImageW(
                hinstance,
                resource,
                IMAGE_ICON,
                GetSystemMetrics(cx),
                GetSystemMetrics(cy),
                LR_DEFAULTCOLOR,
            );
            if !icon.is_null() {
                SendMessageW(hwnd, WM_SETICON, kind as WPARAM, icon as LPARAM);
            }
        }
    }
}

/// Audio output whose backend (stream or idle queue) must outlive the sink.
struct Audio {
    sink: Sink,
    _backend: Box<dyn std::any::Any>,
}

/// Opens the default audio device; falls back to a silent sink when muted or unavailable.
fn open_audio(args: &Args) -> Audio {
    let silent = || {
        let (sink, queue) = Sink::new_idle();
        Audio {
            sink,
            _backend: Box::new(queue),
        }
    };

    if args.mute {
        return silent();
    }

    let audio = match OutputStream::try_default() {
        Ok((stream, handle)) => match Sink::try_new(&handle) {
            Ok(sink) => Audio {
                sink,
                _backend: Box::new(stream),
            },
            Err(e) => {
                eprintln!("Warning: cannot create audio sink ({e}); audio disabled.");
                silent()
            }
        },
        Err(e) => {
            eprintln!("Warning: no audio output available ({e}); audio disabled.");
            silent()
        }
    };
    audio.sink.set_volume(args.volume);
    audio
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();

    let window = Window::new(
        "RustedBytes - BytePusherVM",
        SCREEN_WIDTH,
        SCREEN_HEIGHT,
        WindowOptions {
            scale: args.scale.into(),
            ..WindowOptions::default()
        },
    )
    .map_err(|e| format!("cannot create window: {e}"))?;
    #[cfg(windows)]
    set_window_icon(&window);

    let audio = open_audio(&args);

    let mut vm = vm::VirtualMachine::new(window, audio.sink, args.fps);

    vm.load_rom(&args.rom)?;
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
