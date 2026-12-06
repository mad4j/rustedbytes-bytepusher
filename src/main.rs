use clap::Parser;
use minifb::{Scale, Window, WindowOptions};
use rodio::{OutputStream, Sink};

use std::cell::RefCell;
use std::rc::Rc;

mod audio;
mod cpu;
mod keyboard;
mod memory;
mod screen;
mod vm;

use crate::vm::SCREEN_HEIGHT;
use crate::vm::SCREEN_WIDTH;

/// Command-line arguments for the BytePusher VM
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// File path of ROM BytePusher
    rom: String,
    /// Window scaling factor (1, 2)
    #[arg(long, default_value_t = 1)]
    scale: u32,
}

/// Sets the window icon from the icon resource embedded in the executable (ID 1).
#[cfg(windows)]
fn set_window_icon(window: &Window) {
    use winapi::shared::minwindef::{LPARAM, WPARAM};
    use winapi::um::libloaderapi::GetModuleHandleW;
    use winapi::um::winuser::{
        ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW, SM_CXICON, SM_CXSMICON,
        SM_CYICON, SM_CYSMICON, SendMessageW, WM_SETICON, GetSystemMetrics,
    };

    unsafe {
        let hinstance = GetModuleHandleW(std::ptr::null());
        let hwnd = window.get_window_handle() as winapi::shared::windef::HWND;
        // MAKEINTRESOURCE(1)
        let resource = 1usize as *const u16;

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

/// Main function to run the BytePusher VM
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();

    let scale = match args.scale {
        1 => Scale::X1,
        2 => Scale::X2,
        _ => {
            eprintln!(
                "Invalid scale value: {}. Allowed values: 1, 2.",
                args.scale
            );
            std::process::exit(1);
        }
    };

    let window = Window::new(
        "RustedBytes - BytePusherVM",
        SCREEN_WIDTH,
        SCREEN_HEIGHT,
        WindowOptions {
            scale,
            ..WindowOptions::default()
        },
    )?;
    #[cfg(windows)]
    set_window_icon(&window);
    let window = Rc::new(RefCell::new(window));

    let (_stream, stream_handle) = OutputStream::try_default()?;
    let sink = Rc::new(RefCell::new(Sink::try_new(&stream_handle)?));

    let mut vm = vm::VirtualMachine::new(Rc::clone(&window), Rc::clone(&sink));

    vm.load_rom(&args.rom)?;
    vm.run()?;

    Ok(())
}
