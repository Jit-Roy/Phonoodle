<div align="center">
  <img src="assets/icons/app_icon.png" alt="Phonoodle Logo" width="160" />
  <br />
  <img src="assets/icons/phonoodle_title.svg" alt="Phonoodle" width="260" />

  <br /><br />

  <p><strong>Visual node-based low-latency Windows audio routing studio &amp; virtual device router.</strong></p>

  <p>
    <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11-0078D6?style=for-the-badge&logo=windows&logoColor=white" alt="Platform" />
    <img src="https://img.shields.io/badge/Language-Rust%202024-DEA584?style=for-the-badge&logo=rust&logoColor=white" alt="Rust 2024" />
    <img src="https://img.shields.io/badge/UI-egui%20%2F%20eframe-F59E0B?style=for-the-badge" alt="egui / eframe" />
    <img src="https://img.shields.io/badge/Engine-Native%20WASAPI-00599C?style=for-the-badge" alt="Native WASAPI" />
    <img src="https://img.shields.io/badge/License-MIT-F59E0B?style=for-the-badge" alt="MIT License" />
    <a href="https://github.com/Jit-Roy/Phonoodle/releases/tag/v1"><img src="https://img.shields.io/badge/Release-v1-7719AA?style=for-the-badge&logo=github&logoColor=white" alt="Release v1" /></a>
  </p>

  <br />

  ![Phonoodle Studio](assets/screenshot.png)
</div>

---

## Workspace Architecture

```text
Phonoodle/
├── Cargo.toml          # Rust package manifest & dependencies
├── Cargo.lock          # Locked dependency versions
├── src/
│   ├── main.rs         # Desktop entry point & borderless viewport setup
│   ├── lib.rs          # Library root exporting core, engine, and ui
│   ├── window_frame.rs # Custom Win32 borderless window frame & Aero Snap
│   ├── core/           # Graph model, node catalog, undo/redo history, JSON cache
│   ├── engine/         # WASAPI capture/output, graph snapshot compiler, player, recorder & dsp/
│   └── ui/             # Custom egui patchbay canvas, titlebar/tabs, palette, terminal & icons
├── tests/              # Integration tests (model, dsp, engine, ui)
└── assets/             # Embedded SVG/ICO/PNG icons and branding assets
```

## Download (Standalone Release)

Ready-to-run standalone executable for Windows (zero runtime dependencies):

- **Latest Release:** [**Phonoodle v1**](https://github.com/Jit-Roy/Phonoodle/releases/tag/v1)
- **Direct Download:** [**Phonoodle-v1-windows-x64.zip**](https://github.com/Jit-Roy/Phonoodle/releases/download/v1/Phonoodle-v1-windows-x64.zip)

Extract the zip archive and run `Phonoodle.exe`.

## Requirements (Building from Source)

- **Operating System:** Windows 10 (build 20348+) or Windows 11 (x64)
  > Windows 10/11 WASAPI Process Loopback support is required for per-application audio capture.
- **Rust Toolchain:** Rust `1.95+` (Edition 2024) with the `x86_64-pc-windows-msvc` target and Visual Studio C++ Build Tools.
- **Optional Virtual Audio Drivers:** [VB-Cable](https://vb-audio.com/Cable/), VoiceMeeter, Virtual Audio Cable, or Elgato Wave Link for virtual input/output routing endpoints.

## Running & Testing

```powershell
# Run in release mode
cargo run --release -p phonoodle

# Run clippy and all workspace tests
cargo clippy --all-targets
cargo test --workspace
```

## Building a Standalone Binary

```powershell
# Compile target\release\phonoodle.exe
cargo build --release -p phonoodle
```

## Cache Location

Phonoodle stores its workspace cache (`workspace_cache.json` — open tabs, node layouts, device/app selections, and dock state) in Windows `LocalAppData`:

```text
%LOCALAPPDATA%\Phonoodle
```

## Supported Virtual Audio Drivers

Phonoodle detects standard Windows virtual audio drivers through WASAPI shared mode by matching driver friendly names (`virtual`, `cable`, `voicemeeter`, and `wave link`):

- **VB-Audio CABLE**: VB-Cable Standard, A+B, and C+D virtual audio cables.
- **VB-Audio VoiceMeeter**: VoiceMeeter Input / Output, VoiceMeeter Aux, and VoiceMeeter VAIO3.
- **Virtual Audio Cable (VAC)**: Eugene Muzychenko VAC lines 1–N.
- **Elgato Wave Link**: Virtual routing channels (System, Game, Music, Browser, Voice Chat, SFX, Aux).
- **Windows Virtual & Loopback Endpoints**: Steam Streaming Audio, OBS Virtual Audio, and system-defined virtual endpoints.

## License

This project is licensed under the **MIT License** — see the [LICENSE](LICENSE) file for details.
