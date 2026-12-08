# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added

- Emulator controls: `P` pause, `N` single frame step, `F5` restart, `F11` fullscreen.
- Save states: `F6` saves and `F7` loads the whole memory to `<rom name>.state`.
- Command-line options `--scale` (1, 2, 4, 8), `--fullscreen`, `--fps`, `--volume`, `--mute` and `--keymap`.
- Configurable keypad layout through a keymap file.
- Runtime audio controls: `F8` mutes and unmutes, `Page Up` / `Page Down` change the volume.
- Measured frame rate in the window title; the window is now resizable.
- Unit tests for CPU, keyboard, audio, screen, save states and frame pacing, and ROM regression tests based on frame hashes.
- GitHub Actions workflows for CI (format, clippy, tests) and for release binaries.

### Changed

- The screenshot key is now `F12`: `S` is a keypad key and used to also save a screenshot.
- Keys are sampled every frame, so a key can no longer remain stuck when its release event is lost.
- Audio buffers are always queued, silent ones included, to stay in sync with the video; the queue is bounded to avoid growing latency.
- Frame pacing resynchronizes after a late frame instead of speeding up to catch up, and the late-frame warning is printed at most once per second.
- Errors are reported as `Error: ...`; the VM keeps running without sound when no audio device is available.
- The binary uses the library crate, and the shared `Rc<RefCell>` state was removed: the VM owns the memory, window and audio sink.
- Save states are compressed with LZ4 and are much smaller than 16 MiB; uncompressed states of earlier versions can still be loaded.
- Rendering no longer copies the framebuffer twice per frame.
- The ROM is read and validated before the window and the audio device are opened, so a missing or oversized ROM no longer flashes an empty window.
- `Cargo.lock` is now tracked.

### Fixed

- Screenshots from a new run overwrote the `screenshot_NNNN.png` files of previous runs; the first free name is now used.
- Loading a ROM larger than 16 MiB panicked; it now reports an error.
- Executing an instruction at the end of the address space panicked.
- Clippy warning about the window icon resource pointer.

## 0.2.1 and earlier

See the [commit history](https://github.com/mad4j/rustedbytes-bytepusher/commits/main) and the repository tags.
