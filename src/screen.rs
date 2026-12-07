use crate::{
    memory::Memory,
    vm::{SCREEN_BUFFER_SIZE, SCREEN_HEIGHT, SCREEN_WIDTH},
};
use image::{ImageBuffer, Rgb};
use minifb::Window;

pub struct ScreenHandler {
    pub palette: [u32; 256],
    pub memory_register_addr: usize,
    /// Reusable ARGB buffer, so no allocation or intermediate copy is needed per frame.
    frame: Vec<u32>,
}

impl ScreenHandler {
    pub fn new(memory_register_addr: usize) -> Self {
        Self {
            palette: Self::init_palette(),
            memory_register_addr,
            frame: vec![0; SCREEN_BUFFER_SIZE],
        }
    }

    pub fn render_frame(
        &mut self,
        memory: &Memory,
        window: &mut Window,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let pixels = Self::screen_pixels(memory, self.memory_register_addr);

        for (screen_pixel, &pixel) in self.frame.iter_mut().zip(pixels) {
            *screen_pixel = self.palette[pixel as usize];
        }

        window.update_with_buffer(&self.frame, SCREEN_WIDTH, SCREEN_HEIGHT)?;

        Ok(())
    }

    pub fn save_screen_png(
        &self,
        memory: &Memory,
        file_index: u32,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let pixels = Self::screen_pixels(memory, self.memory_register_addr);
        let mut img_buf = ImageBuffer::new(SCREEN_WIDTH as u32, SCREEN_HEIGHT as u32);
        for (i, pixel) in pixels.iter().enumerate() {
            let color = self.palette[*pixel as usize];
            let r = ((color >> 16) & 0xFF) as u8;
            let g = ((color >> 8) & 0xFF) as u8;
            let b = (color & 0xFF) as u8;
            let x = (i % SCREEN_WIDTH) as u32;
            let y = (i / SCREEN_WIDTH) as u32;
            img_buf.put_pixel(x, y, Rgb([r, g, b]));
        }
        let filename = format!("screenshot_{:04}.png", file_index);
        img_buf.save(&filename)?;
        Ok(())
    }

    /// Web-safe palette: 216 colors, the remaining entries are black.
    fn init_palette() -> [u32; 256] {
        let mut palette: [u32; 256] = [0; 256];
        for (idx, val) in palette.iter_mut().enumerate() {
            if idx >= 216 {
                break;
            }
            *val = ((idx as u32 / 36 * 0x33) << 16)
                | ((idx as u32 / 6 % 6 * 0x33) << 8)
                | (idx as u32 % 6 * 0x33);
        }
        palette
    }

    /// Borrows the pixel data of the current frame directly from memory.
    pub fn screen_pixels(memory: &Memory, register_addr: usize) -> &[u8] {
        let graphics_addr = (memory[register_addr] as usize) << 16;
        &memory[graphics_addr..graphics_addr + SCREEN_BUFFER_SIZE]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::{MEMORY_SIZE, SCREEN_REGISTER_ADDR};

    #[test]
    fn palette_is_web_safe_then_black() {
        let palette = ScreenHandler::init_palette();
        assert_eq!(palette[0], 0x000000);
        assert_eq!(palette[1], 0x000033);
        assert_eq!(palette[6], 0x003300);
        assert_eq!(palette[36], 0x330000);
        assert_eq!(palette[215], 0xFFFFFF);
        assert!(palette[216..].iter().all(|&c| c == 0));
    }

    #[test]
    fn screen_pixels_follow_screen_register() {
        let mut mem = Memory::new(MEMORY_SIZE);
        mem[SCREEN_REGISTER_ADDR] = 0x02;
        mem[0x02_0000] = 7;
        mem[0x02_0000 + SCREEN_BUFFER_SIZE - 1] = 9;

        let pixels = ScreenHandler::screen_pixels(&mem, SCREEN_REGISTER_ADDR);

        assert_eq!(pixels.len(), SCREEN_BUFFER_SIZE);
        assert_eq!(pixels[0], 7);
        assert_eq!(pixels[SCREEN_BUFFER_SIZE - 1], 9);
    }
}
