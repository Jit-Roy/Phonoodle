<div align="center">
  <img src="assets/icons/app_icon.png" alt="Phonoodle Logo" width="160" />
  <br />
  <img src="assets/icons/phonoodle_title.svg" alt="Phonoodle" width="260" />

  <br /><br />

  <p><strong>Visual node-based low-latency Windows audio routing studio &amp; virtual device router.</strong></p>

  <p>
    <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11-0078D6?style=for-the-badge&logo=windows&logoColor=white" alt="Platform" />
    <img src="https://img.shields.io/badge/Python-3.10%2B-3776AB?style=for-the-badge&logo=python&logoColor=white" alt="Python" />
    <img src="https://img.shields.io/badge/UI-PySide6%20(Qt%206)-41CD52?style=for-the-badge&logo=qt&logoColor=white" alt="PySide6" />
    <img src="https://img.shields.io/badge/Engine-C%2B%2B20%20WASAPI-00599C?style=for-the-badge&logo=cplusplus&logoColor=white" alt="C++20 WASAPI" />
    <img src="https://img.shields.io/badge/Build-PyInstaller-1B1F27?style=for-the-badge" alt="PyInstaller" />
    <img src="https://img.shields.io/badge/License-MIT-F59E0B?style=for-the-badge" alt="MIT License" />
    <a href="https://github.com/Jit-Roy/Phonoodle/releases/tag/v1"><img src="https://img.shields.io/badge/Release-v1-7719AA?style=for-the-badge&logo=github&logoColor=white" alt="Release v1" /></a>
  </p>

  <br />

  ![Phonoodle Studio](assets/screenshot.png)
</div>

---

## Download (Standalone Release)

Ready-to-run portable standalone build for Windows (no Python or development environment setup required):

- 📦 **Latest Release:** [**Phonoodle v1**](https://github.com/Jit-Roy/Phonoodle/releases/tag/v1)
- 💾 **Direct Download:** [**Phonoodle-v1-windows-x64.zip**](https://github.com/Jit-Roy/Phonoodle/releases/download/v1/Phonoodle-v1-windows-x64.zip) (~35.8 MB)

Simply extract the zip archive and run `Phonoodle.exe`.

## Requirements

- **Operating System:** Windows 10 (build 20348+) or Windows 11 (x64)
  > Windows 10/11 WASAPI Process Loopback support is required for per-application audio capture.
- **Python:** Python `3.10` – `3.12` (when running from source or building the executable)
- **Visual C++ Redistributable:** Microsoft Visual C++ Redistributable (x64)
- **No CMake or C++ Compiler Required:** A precompiled native audio engine (`assets/bin/phonoodle_engine.dll`) is already bundled in this repository, so end users do **not** need CMake or Visual Studio Build Tools.
- **Optional Virtual Audio Cables:** [VB-Cable](https://vb-audio.com/Cable/) or similar virtual audio drivers if you want virtual cable input/output routing endpoints.

## Installing Requirements

Create a virtual environment and install the Python dependencies:

```powershell
python -m venv .venv
.\.venv\Scripts\Activate.ps1
pip install -r requirements.txt
```

## Running the App

Launch Phonoodle directly from source (no CMake build step needed):

```powershell
python main.py
```

Or run the package module directly:

```powershell
python -m phonoodle
```

## Building the Executable

A preconfigured [`Phonoodle.spec`](Phonoodle.spec) and build script (`scripts/build.py`) are included to bundle `assets/`, the precompiled `phonoodle_engine.dll`, and the application icon (`assets/icons/app_icon.ico`):

```powershell
# Build the standalone executable and portable zip archive:
python scripts/build.py

# Or run PyInstaller directly:
pyinstaller Phonoodle.spec --noconfirm
```

The standalone bundle is written to `dist\Phonoodle\Phonoodle.exe` (and packaged to `dist\Phonoodle-v1-windows-x64.zip`). End users can run it directly with zero CMake or Python setup.

## Cache Location

Phonoodle stores its workspace cache (`workspace_cache.json` — open tabs, node layouts, device/app selections, and dock state) in the Windows `LocalAppData` folder:

```text
%LOCALAPPDATA%\Phonoodle
```

(Typically `C:\Users\<YourUsername>\AppData\Local\Phonoodle\workspace_cache.json`.)

## Supported Virtual Audio Drivers

Phonoodle detects and integrates with standard Windows virtual audio drivers through WASAPI shared mode. The engine's `DeviceManager` automatically recognizes virtual endpoints by inspecting driver friendly names (matching `virtual`, `cable`, `voicemeeter`, and `wave link`):

- **VB-Audio CABLE**: VB-Cable Standard, A+B, and C+D virtual audio cables.
- **VB-Audio VoiceMeeter**: VoiceMeeter Input / Output, VoiceMeeter Aux, and VoiceMeeter VAIO3.
- **Virtual Audio Cable (VAC)**: Eugene Muzychenko VAC lines 1–N.
- **Elgato Wave Link**: Virtual routing channels (System, Game, Music, Browser, Voice Chat, SFX, Aux).
- **Windows Virtual & Loopback Endpoints**: Steam Streaming Audio, OBS Virtual Audio, and system-defined virtual endpoints.

Virtual inputs and outputs are marked with `is_virtual = true` in device lists, allowing Phonoodle to route inter-application audio without hardware loopback cables.

## License & Third-Party Notices

This project is licensed under the **MIT License** — see the [LICENSE](LICENSE) file for details.

### Third-Party Libraries (LGPLv3)
Phonoodle utilizes **PySide6** and **Qt6**, which are licensed under the **GNU Lesser General Public License version 3 (LGPLv3)**. Phonoodle interfaces with Qt dynamically via shared libraries (`.pyd` and `.dll`). In compliance with LGPLv3, users have the right to inspect, modify, and relink the Qt/PySide6 libraries used by Phonoodle (including replacing the Qt binaries inside `_internal/PySide6/` in the standalone distribution). Upstream Qt source code is available at [qt.io](https://download.qt.io/official_releases/qt/) and [code.qt.io](https://code.qt.io/cgit/pyside/pyside-setup.git).
