# RustedBytes - A BytePusher VM in Rust

![Logo](resources/logo-128x128.png)

RustedBytes-BytePusher is a Rust implementation of the BytePusher Virtual Machine, a simple virtual computer architecture designed for demoscene programming and low-level system experimentation.

## What is the BytePusher VM?

The BytePusher VM is a minimalist virtual machine, created to be easy to implement and understand. It is often used to produce demos, games, or visual and audio experiments, thanks to its deterministic architecture and directly accessible video/audio memory.

Main features of the BytePusher VM:

- 16 MiB linear memory
- Color video framebuffer (256x256 pixels, 216-color palette)
- 8-bit audio
- No conditional instructions: only copy and jump operations

For more details on the BytePusher VM specification, see the references below.

## Usage

```sh
cargo run --release -- <rom.BytePusher> [options]
```

Example:

```sh
cargo run --release -- roms/Nyan.BytePusher --scale 4 --volume 0.5
```

### Options

| Option | Description | Default |
|---|---|---|
| `--scale <1\|2\|4\|8>` | Window scaling factor | `1` |
| `--fullscreen` | Start in fullscreen mode (see the note below) | off |
| `--fps <1-240>` | Emulation speed in frames per second; the audio pitch follows it | `60` |
| `--volume <0.0-1.0>` | Audio volume | `1.0` |
| `--mute` | Disable audio output | off |
| `--keymap <file>` | Keypad configuration file (see below) | built-in layout |

If no audio device is available, the VM prints a warning and keeps running without sound.

### Keypad

The 16-key BytePusher keypad is mapped to the left side of a QWERTY keyboard:

```
Keypad        Keyboard
1 2 3 C       1 2 3 4
4 5 6 D       Q W E R
7 8 9 E       A S D F
A 0 B F       Z X C V
```

To use a different layout, pass a file with `--keymap`. Each line assigns a host key to a keypad value, and overrides the default for that value:

```
# <keypad value (0-F)> = <key>
5 = Up
8 = Down
7 = Left
9 = Right
```

Accepted keys: letters, digits, `NumPad0`-`NumPad9`, `Up`, `Down`, `Left`, `Right`, `Space`, `Enter` and `Tab`. `P` and `N` are reserved for the emulator controls, and a key cannot be assigned to two keypad values: when moving a key already used by another value (for example `Q`), remap that value too.

### Emulator controls

| Key | Action |
|---|---|
| `Esc` | Quit |
| `P` | Pause / resume |
| `N` | Execute a single frame (while paused) |
| `F5` | Restart the ROM |
| `F6` | Save the state to `<rom name>.state` in the current directory |
| `F7` | Load the state saved with `F6` |
| `F11` | Toggle fullscreen |
| `F12` | Save a screenshot as `screenshot_NNNN.png` in the current directory (existing files are never overwritten) |
| `F8` | Mute / unmute the audio |
| `Page Up` / `Page Down` | Raise / lower the volume by 10% |

The window is resizable and keeps the aspect ratio. The measured frame rate is shown in the window title.

> **Note:** the windowing library has no native fullscreen mode. Fullscreen is a borderless window scaled by the largest integer factor that fits the screen, so it may not fill the whole screen.

A save state is the whole 16 MiB memory of the VM, compressed with LZ4 (a mostly empty memory takes well under 1 MiB). States saved uncompressed by earlier versions can still be loaded.

## Included ROMs

The `roms` directory contains these programs, listed in the [BytePusher page on esolangs.org](https://esolangs.org/wiki/BytePusher) (except `Noise`, `RandomPattern` and `Lenna`). Run any of them with `cargo run --release -- roms/<file>`.

| ROM | Description | Author |
|---|---|---|
| `Palette_Test.BytePusher` | Shows the colors of all 256 possible pixel values; the last 40 are unused and must be black | Javamannen |
| `Keyboard_Test.BytePusher` | Shows the state of the sixteen keypad keys | Javamannen |
| `Audio_Test.BytePusher` | Plays 8 bars of music in a loop, drawing the waveform like an oscilloscope | Javamannen |
| `Scrolling_Logo.BytePusher` | Scrolling BytePusher logo that wraps around the screen edges | Javamannen |
| `Sine_Scroller.BytePusher` | Multi-colored sine scroller | Javamannen |
| `Sprites.BytePusher` | Sprites moving in several patterns over a background image | Javamannen |
| `Munching_Squares.BytePusher` | The "munching squares" display hack, written in PUSHEM | Zzo38 |
| `Invert_Loop_Sine.BytePusher` | Alternative audio test | Ben Russell |
| `Nyan.BytePusher` | "Nyan Cat" animation, without sound | Nucular |
| `Langton_Ant.BytePusher` | Langton's Ant cellular automaton | Julien Delplanque |
| `fire.BytePusher` | Animated fire effect (1632 bytes, designed for 30 fps) | Blashyrkh |
| `snow.bp` | Snowfall simulation in 9728 bytes | True-grue |
| `Snake.BytePusher` | Playable Snake game with title and game over screens. Any key starts the game; with the default keypad layout move with `W` (up), `Q`/`A` (left), `E`/`D` (right) and `S` (down) | Mad4J |
| `Catwalk.BytePusher` | Video test ROM | Mad4J |
| `Noise.BytePusher` | Video test ROM with random noise | Mad4J |
| `AnimatedNoise.BytePusher` | Animated random noise over 4 different frames | Mad4J |
| `Evy.BytePusher` | Image test ROM | Mad4J |
| `Lenna.BytePusher` | Image test ROM | Mad4J |
| `RandomPattern.BytePusher` | Image test ROM with a random pattern | Mad4J |

The ROMs by Mad4J are built with [rustedbytes-bytepusher-rombuilder](https://github.com/mad4j/rustedbytes-bytepusher-rombuilder).

## Implementation

![RustedBytes - BytePusher VM architecture](docs/components.png)

This project implements the BytePusher VM in Rust, using:

- **minifb** for window, keyboard and video framebuffer management
- **rodio** for audio output
- **clap** for command-line argument parsing
- **image** for screenshots
- **spin_sleep** for accurate frame pacing

The project is a library with a thin binary on top of it:

- `cpu.rs`: BytePusher CPU logic
- `memory.rs`: virtual memory management
- `screen.rs`: framebuffer rendering and screenshots
- `audio.rs`: audio generation and output
- `keyboard.rs`: keypad input and key mapping configuration
- `state.rs`: save states
- `window.rs`: window creation (windowed and fullscreen) and icon
- `vm.rs`: virtual machine orchestration, frame pacing and emulator controls
- `main.rs`: command-line interface and application entry point

## Development

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Besides the unit tests, `tests/rom_regression.rs` runs ROMs from the `roms` directory without a window and compares a hash of the resulting frame with a recorded reference. If you change the emulation behavior on purpose, update the hashes reported by the failing test.

The same checks run on every push and pull request (see `.github/workflows/ci.yml`). Pushing a tag like `1.2.3` builds the release binaries for Windows, Linux and macOS and publishes them on GitHub (see `.github/workflows/release.yml`). Changes are listed in [CHANGELOG.md](CHANGELOG.md).

On Linux, building requires the development packages of ALSA, X11 and Wayland (for example `libasound2-dev`, `libx11-dev`, `libxkbcommon-dev` and `libwayland-dev` on Debian/Ubuntu).

## References

- [BytePusher specification (esolangs.org)](https://esolangs.org/wiki/BytePusher)
- [BytePusher reference implementation (GitHub)](https://github.com/gwern/BytePusher)
- [minifb crate (docs.rs)](https://docs.rs/minifb/)
- [rodio crate (docs.rs)](https://docs.rs/rodio/)
