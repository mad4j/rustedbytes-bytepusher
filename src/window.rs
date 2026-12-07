use minifb::{Scale, ScaleMode, Window, WindowOptions};

use crate::vm::{SCREEN_HEIGHT, SCREEN_WIDTH};

pub const WINDOW_TITLE: &str = "RustedBytes - BytePusherVM";

/// Creates the VM window. The window is resizable and keeps the aspect ratio.
///
/// minifb has no native fullscreen mode, so "fullscreen" is a borderless, always-on-top
/// window placed at the top-left corner and scaled by the largest integer factor that fits the screen.
pub fn create_window(scale: Scale, fullscreen: bool) -> Result<Window, minifb::Error> {
    let options = if fullscreen {
        WindowOptions {
            borderless: true,
            title: false,
            topmost: true,
            scale: Scale::FitScreen,
            scale_mode: ScaleMode::AspectRatioStretch,
            ..WindowOptions::default()
        }
    } else {
        WindowOptions {
            resize: true,
            scale,
            scale_mode: ScaleMode::AspectRatioStretch,
            ..WindowOptions::default()
        }
    };

    let mut window = Window::new(WINDOW_TITLE, SCREEN_WIDTH, SCREEN_HEIGHT, options)?;
    if fullscreen {
        window.set_position(0, 0);
    }
    #[cfg(windows)]
    set_window_icon(&window);
    Ok(window)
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
