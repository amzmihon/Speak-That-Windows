# 🗣️ SpeakThat + ADHD Bionic Reader Suite

> **Pure-Rust offline Windows accessibility suite (`v0.3.0`)**: highlight any text and press **`Ctrl + Space`** or click **`Mouse 4 (Back)`** to hear instant neural speech, dictate anywhere offline with **`Mouse 5 (Forward)`** (`Parakeet-TDT 0.6B v3`), apply ADHD Bionic Reading, or open Reader View — with single-instance tray mode, game blacklist protection, and zero Python dependencies.

```powershell
irm https://raw.githubusercontent.com/amzmihon/Speak-That-Windows/main/install.ps1 | iex
```

![SpeakThat Demo](assets/demo.gif)

[![Website](https://img.shields.io/badge/Website-amzmihon.com-6366F1?style=flat-square&logo=google-chrome&logoColor=white)](https://amzmihon.com/Speak-That-Windows)
[![GitHub](https://img.shields.io/badge/GitHub-amzmihon%2FSpeak--That--Windows-181717?style=flat-square&logo=github&logoColor=white)](https://github.com/amzmihon/Speak-That-Windows)
[![Release](https://img.shields.io/badge/Release-v0.3.0-10B981?style=flat-square)](https://github.com/amzmihon/Speak-That-Windows/releases/tag/v0.3.0)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%20%7C%2011%20x64-0078D4?style=flat-square&logo=windows&logoColor=white)](https://amzmihon.com/Speak-That-Windows)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg?style=flat-square)](LICENSE)
[![CI](https://img.shields.io/github/actions/workflow/status/amzmihon/Speak-That-Windows/ci.yml?branch=main&style=flat-square&label=CI)](https://github.com/amzmihon/Speak-That-Windows/actions)

🌐 **Official Website**: [https://amzmihon.com/Speak-That-Windows](https://amzmihon.com/Speak-That-Windows)  
🐙 **Source Code**: [https://github.com/amzmihon/Speak-That-Windows](https://github.com/amzmihon/Speak-That-Windows)  
🚀 **Latest Release**: [SpeakThat + ADHD Bionic Reader v0.3.0](https://github.com/amzmihon/Speak-That-Windows/releases/tag/v0.3.0)  
📘 **Project Knowledge & Dev Log**: [knowledge.md](knowledge.md)

---

## ⚡ Pure-Rust Architecture (~18.5 MB, Zero Python)

Version **0.3.0** ships a **100% native Rust (`speakthat.exe`)** offline voice + reading suite:
- **~18.5 MB standalone Windows installer** (down from 114.8 MB Python) with **zero Python, `.venv`, or external runtime dependencies**.
- **Native ONNX Runtime + 24 kHz Audio**: Embedded compressed US + GB Misaki English G2P lexicons (`src/audio/g2p.rs`) + `paradee_int8.onnx` executed directly via `ort` and streamed through `rodio` (`src/audio/tts.rs`).
- **Live Offline Speech-to-Text (`cpal` + Parakeet-TDT 0.6B v3):** On-demand 4-file ONNX bundle (`~670 MB` with `< 1 MB` RAM streaming SHA-256 verification), 16 kHz normalized microphone capture, automatic `-24 dB` TTS ducking, 5-minute idle session unload, and modifier-safe Unicode injection (`src/input/injector.rs`).
- **Instant Startup & Game Blacklist Protection:** Sub-second cold boot (`windows_subsystem = "windows"`), diagnostics in `%LOCALAPPDATA%\SpeakThat\speakthat.log`, and low-overhead `process_blacklist` bypass (`cs2.exe`, `valorant.exe`, `dota2.exe`, `league of legends.exe`, `blender.exe`, `acad.exe`) inside `src/input/hook.rs`.

---

## 📦 Download & Installation

### 📥 Direct Release Downloads (`v0.3.0`)

| Package | Direct Download | File Size | Recommended For |
| :--- | :---: | :---: | :--- |
| **Windows GUI Installer** | [⬇️ **Download `SpeakThat-Setup-v0.3.0.exe`**](https://github.com/amzmihon/Speak-That-Windows/releases/download/v0.3.0/SpeakThat-Setup-v0.3.0.exe) | `~18.5 MB` | **Most Users.** 1-click user-level Inno Setup wizard. Installs to `%LOCALAPPDATA%\Programs\SpeakThat` with **no admin/UAC prompt**, adds Start Menu shortcuts, and enables silent Windows System Tray auto-start. |
| **Portable Zero-Install Archive** | [⬇️ **Download `SpeakThat-v0.3.0-win64.zip`**](https://github.com/amzmihon/Speak-That-Windows/releases/download/v0.3.0/SpeakThat-v0.3.0-win64.zip) | `~20.1 MB` | **Portable / USB.** Extract anywhere and run `speakthat.exe` directly (use `--minimized` to start hidden in the System Tray). |
| **Latest Release Hub** | [🏷️ **Release Notes & SHA-256 Checksums**](https://github.com/amzmihon/Speak-That-Windows/releases/tag/v0.3.0) | — | View full changelogs, release notes, and verified SHA-256 hashes. |

---

### 🚀 Installation Options

#### Option 1: One-Command PowerShell Install (Fastest)
Open **PowerShell** (press `Win + X` and select **Terminal** or **PowerShell**) and run:
```powershell
irm https://raw.githubusercontent.com/amzmihon/Speak-That-Windows/main/install.ps1 | iex
```
*This queries the latest release, downloads `SpeakThat-Setup-v0.3.0.exe` with progress output, and launches the setup wizard.*

#### Option 2: User-Level Windows Installer (`SpeakThat-Setup-v0.3.0.exe`)
1. Download [**`SpeakThat-Setup-v0.3.0.exe`**](https://github.com/amzmihon/Speak-That-Windows/releases/download/v0.3.0/SpeakThat-Setup-v0.3.0.exe).
2. Double-click to install per-user into `%LOCALAPPDATA%\Programs\SpeakThat` (no administrator elevation required).
3. On future logins, SpeakThat boots silently into the Windows System Tray (`--minimized`) ready for your global keyboard and mouse shortcuts. Running the installer again cleanly closes any active tray daemon before upgrading.

> [!TIP]
> If Windows SmartScreen displays *"Windows protected your PC"* on first launch (normal for open-source unsigned binaries), click **More info** → **Run anyway**.

#### Option 3: Portable Archive (`SpeakThat-v0.3.0-win64.zip`)
1. Download [**`SpeakThat-v0.3.0-win64.zip`**](https://github.com/amzmihon/Speak-That-Windows/releases/download/v0.3.0/SpeakThat-v0.3.0-win64.zip).
2. Extract all files into any folder and double-click **`speakthat.exe`**.

---

### 🖥️ System Requirements
- **OS**: Windows 10 or Windows 11 (64-bit x64).
- **RAM**: ~150 MB free memory.
- **CPU**: Standard x64 processor (Paradee 8M runs natively on CPU; no GPU required).
- **Network**: **100% Offline** for TTS & Bionic Reading (`paradee_int8.onnx` is pre-bundled).

---

## 🔄 Always-On Background Behavior

SpeakThat operates like an always-available desktop utility (similar to IDM):
- **Single-Instance Lock:** Protected by a Win32 named mutex (`Local\SpeakThat_SingleInstance_Mutex`). Launching `speakthat.exe` while it is already running focuses and reveals the existing **Settings Dashboard** instead of opening duplicate instances.
- **Close-to-Tray:** Clicking the Dashboard's **`X`** button hides the window to the **Windows Notification Area (System Tray)** while global hooks and audio remain active. Right-click the tray icon for **Open Dashboard**, **Toggle Bionic Reading**, **Stop Speaking**, and **Exit SpeakThat**, or double-click to reopen.
- **Silent Windows Auto-Start (`--minimized`):** Passing `--minimized` (or `--background`) boots straight into the System Tray with zero window flash. Toggle automatic Windows startup anytime from **Shortcuts → Startup & Background** (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`).
- **Floating Cursor Stop Pill & Dictation Status HUD:** A compact, always-on-top, non-activating pill (`src/ui/hud.rs`) appears beside your cursor/selection during TTS playback with **`Play/Pause`**, a red **`Stop`** button, and live sentence text — and switches cleanly into a status pill (`Listening...` / `Transcribing...`) during dictation.
- **Process Blacklist Protection (`src/input/hook.rs`):** Global hotkeys and side-button intercepts automatically pass through untouched while blacklisted games or CAD tools (`cs2.exe`, `valorant.exe`, `dota2.exe`, `league of legends.exe`, `blender.exe`, `acad.exe`) are focused.

---

## ⌨️ Global Shortcuts (Dual Keyboard + Mouse)

Every action supports **both** an active keyboard chord and an optional multi-button mouse binding **simultaneously**:

| Action | Default Keyboard | Default Mouse | Description |
| :--- | :---: | :---: | :--- |
| **Speak Selection (Start/Stop TTS)** | **`Ctrl + Space`** | **`Mouse 4 (Back)`** | Reads highlighted text in any Windows app via Paradee 8M; clicking **Mouse 4** again while speaking toggles playback off immediately. |
| **Stop Speaking (TTS)** | **`Ctrl + Shift + X`** | `None` | Immediately halts active speech playback and hides the floating HUD. |
| **Push-to-Talk (Start/Stop STT)** | **`Ctrl + Shift + D`** | **`Mouse 5 (Forward)`** (`0 ms`) | Click toggle for offline dictation via `cpal` 16 kHz capture + NVIDIA Parakeet-TDT 0.6B v3; ducks TTS `-24 dB` while listening and types transcribed text via `SendInput`. |
| **Open Home Dashboard** | **`Ctrl + Shift + S`** | `None` | Opens and focuses the Settings Dashboard from anywhere (also accepts 1-key bindings). |
| **Toggle Bionic Reading** | **`Alt + B`** | `None` | Converts highlighted text in place using Unicode bold prefixes honoring live `fixation_ratio`. |
| **Toggle Native Reader View** | **`Alt + R`** | `None` | Opens selected text in a distraction-free Reader View window (`Dark`, `Black`, `Sepia`, `Light` themes) with live `fixation_ratio` sync. |

*All shortcuts include collision-safety checks (`src/input/catalog.rs`) and can be customized live in the **Shortcuts** tab.*

---

## 🧠 ADHD Bionic Reader Extensions & Offline Dictation

- **Cross-Browser Extensions (`ADHD_Bionic-Reader/` → `extensions/` in releases):** Unpacked **Chromium** (`Chrome`, `Edge`, `Brave`, `Opera`, `Opera GX`, `Vivaldi`) and **Firefox** extensions live under `ADHD_Bionic-Reader/` in source and bundle into `extensions/chromium` and `extensions/firefox` in packaged releases. Open the **Browsers** tab in the Dashboard to copy the exact extension path or jump directly to your browser's extensions page.
- **Offline Speech-to-Text (`istupakov/parakeet-tdt-0.6b-v3-onnx`):** NVIDIA Parakeet-TDT 0.6B v3 (`~670 MB` 4-file ONNX bundle: `nemo128.onnx`, `encoder-model.int8.onnx`, `decoder_joint-model.int8.onnx`, `vocab.txt`) downloads on demand inside the **Dictation (STT)** tab with `< 1 MB` RAM streaming SHA-256 verification and automatic 5-minute idle session unload (`src/audio/stt.rs`).
- **Voice Personas (`Voice (Paradee)` tab) & Live Bionic Ratio:** Includes **`bf_isabella`** (British Female), **`af_heart`** (American Female), **`am_puck`** (American Male), and **`bm_fable`** (British Male) with adjustable speed (`0.6x`–`2.5x`) and volume, plus instant `fixation_ratio` hot-reloading (`src/bionic/engine.rs`).

---

## 🔨 Building from Source (Rust + Inno Setup)

### Prerequisites
- [Rust Toolchain](https://rustup.rs/) (`stable`)
- *(Optional, for building the Windows `.exe` installer)* [Inno Setup 6](https://jrsoftware.org/isinfo.php) (`ISCC.exe`)

### Build & Test Commands
```powershell
# Run unit tests (runs cleanly offline / headless)
cargo test

# Build optimized release binary -> target\release\speakthat.exe
cargo build --release

# Stage runtime assets into dist\SpeakThat-v0.3.0-win64\ (plus onnxruntime.dll alongside the exe)
$stage = "dist\SpeakThat-v0.3.0-win64"
New-Item -ItemType Directory -Force "$stage\models", "$stage\extensions" | Out-Null
Copy-Item "target\release\speakthat.exe" "$stage\"
Copy-Item "models\paradee_int8.onnx" "$stage\models\"
Copy-Item -Recurse -Force "ADHD_Bionic-Reader\ADHD_Bionic-Reader Extantion Unpacked Loader" "$stage\extensions\chromium"
Copy-Item -Recurse -Force "ADHD_Bionic-Reader\extension_firefox" "$stage\extensions\firefox"

# Compile Windows installer -> dist\SpeakThat-Setup-v0.3.0.exe
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" installer\SpeakThat.iss
```
> Running `cargo run` from the repository automatically resolves `models/paradee_int8.onnx` and `ADHD_Bionic-Reader/` extension directories.

---

## 🛠️ Project Structure

```text
Speak-That-Windows/
├── Cargo.toml                         # Rust dependencies (windows 0.58, ort, rodio, cpal, eframe 0.27, tokio, reqwest)
├── install.ps1                        # One-command PowerShell installer for v0.3.0+ GitHub releases
├── installer/
│   └── SpeakThat.iss                  # User-level Inno Setup 6 installer script (SpeakThat-Setup-v0.3.0.exe)
├── src/                               # Native Rust Windows application
│   ├── main.rs                        # Single-instance mutex, Tokio runtime, Win32 hooks, Dashboard bootstrap
│   ├── config.rs                      # AppConfig persistence & HKCU Windows auto-start registry sync
│   ├── audio/                         # Misaki G2P (g2p.rs), Paradee ONNX + rodio TTS (tts.rs), STT & mic managers
│   ├── bionic/                        # Native Unicode Bionic text engine (engine.rs)
│   ├── clipboard/                     # Modifier-safe synthetic Ctrl+C selection capture (selection.rs)
│   ├── downloader/                    # Resumable Hugging Face CDN downloader for Parakeet-TDT 0.6B v3
│   ├── input/                         # WH_KEYBOARD_LL / WH_MOUSE_LL hooks, chords, catalog, injector
│   └── ui/                            # Settings Dashboard, Reader View, Win32 Stop Pill HUD, System Tray, Browser Detector
├── models/
│   ├── paradee_int8.onnx              # Bundled 8.5 MB quantized Paradee 8M TTS model
│   └── config.json                    # Paradee model configuration
├── assets/                            # App icons, Misaki US/GB compressed lexicons, Paradee vocab config, demo.gif
├── brand/                             # Vector brand symbols, presentation deck, and favicons
├── ADHD_Bionic-Reader/                # Unpacked Chromium & Firefox Bionic Reader extensions + Readability/DarkReader
├── docs/
│   ├── designs/                       # Architecture specs & EGM design documentation
│   └── archive/                       # Archived EGM planning & review reports
├── legacy/
│   └── python-v1/                     # Archived Python v1.x reference implementation & PyInstaller specs
├── .github/
│   ├── workflows/ci.yml               # Automated Windows Rust CI (`cargo test` + `cargo build --release`)
│   └── ISSUE_TEMPLATE/                # Bug report & feature request templates
├── CONTRIBUTING.md                    # Development and contribution guide
├── knowledge.md                       # Project knowledge base, architecture notes & full dev log
├── LICENSE                            # MIT License
└── README.md                          # Documentation
```

---

## 🤝 Contributing

We welcome bug reports, UI enhancements, and new feature contributions! Please read our [**Contributing Guide**](CONTRIBUTING.md) and [**Project Knowledge Base (`knowledge.md`)**](knowledge.md) for architecture notes, development history, and unified Rust + Browser Extension context.

---

## 📄 License

This project is licensed under the **MIT License** — see the [LICENSE](LICENSE) file for details.

---

## 📜 Credits & References
- **Paradee TTS**: [https://github.com/sahilmahendrakar/paradee](https://github.com/sahilmahendrakar/paradee)
- **Model**: [https://huggingface.co/sahilmahendrakar/Paradee-8M-v1.2](https://huggingface.co/sahilmahendrakar/Paradee-8M-v1.2)
- **Base Architecture**: Kokoro-82M / Misaki G2P
- **ONNX Runtime (`ort`)** & **`egui` / `eframe`**
