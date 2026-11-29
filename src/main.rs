mod emu;

use minifb::{self, Key, Window, WindowOptions};

use crate::emu::gameboy::Gameboy;

const WIDTH: usize = 160;
const HEIGHT: usize = 144;

fn main() {
    let mut gameboy = Gameboy::new();
    let rom_path = String::from("ROMs/tetris.gb");

    if let Err(_load) = gameboy.rom.load_rom(rom_path) {
        panic!("Could not find ROM.");
    }

    // TODO: Actual Options Menu
    let mut window_options = WindowOptions::default();
    window_options.scale = minifb::Scale::X4;

    let mut window = Window::new("Gameboy", WIDTH, HEIGHT, window_options).unwrap_or_else(|e| {
        panic!("{}", e);
    });

    window.set_target_fps(60);

    while window.is_open() && !window.is_key_down(Key::Escape) {
        gameboy.select_state = 0xFF;
        gameboy.dpad_state = 0xFF;
        for key in window.get_keys() {
            gameboy.handle_input(key, true);
        }
        for _ in 0..17_500 {
            gameboy.tick();
        }

        window
            .get_keys_released()
            .iter()
            .for_each(|key| gameboy.handle_input(*key, false));

        window
            .update_with_buffer(&gameboy.screen_buffer, WIDTH, HEIGHT)
            .unwrap();
    }
}
