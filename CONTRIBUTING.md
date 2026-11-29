# Contributing to SpeakThat + ADHD Bionic Reader

Thank you for your interest in contributing to **SpeakThat**! We welcome bug fixes, documentation updates, UI polish, and new feature contributions.

---

## 🛠️ Getting Started

### Prerequisites
- **Windows 10 or 11 (64-bit x64)**
- **Rust Toolchain (`stable`)** via [rustup.rs](https://rustup.rs/)
- **Git**

### 1. Clone the Repository
```powershell
git clone https://github.com/amzmihon/Speak-That-Windows.git
cd Speak-That-Windows
```

### 2. Run Tests & Developer Build
```powershell
# Run unit tests cleanly offline
cargo test

# Run the Settings Dashboard & background hooks in debug mode (console logs enabled)
cargo run

# Build optimized release binary -> target\release\speakthat.exe
cargo build --release
```

*(Note: Place `onnxruntime.dll` beside the built executable or in a discoverable runtime path to test local Paradee 8M inference; `models/paradee_int8.onnx` and `ADHD_Bionic-Reader/` extensions resolve automatically from the repository root.)*

---

## 📂 Project Structure

```text
Speak-That-Windows/
├── Cargo.toml                         # Rust dependencies (windows 0.58, ort, rodio, eframe 0.27, tokio)
├── install.ps1                        # One-command PowerShell installer script
├── installer/SpeakThat.iss            # Inno Setup 6 user-level installer script
├── src/                               # Native Rust Windows client
│   ├── main.rs                        # Single-instance mutex, Tokio runtime, hooks, Dashboard launch
│   ├── config.rs                      # AppConfig persistence & Windows startup registry sync
│   ├── audio/                         # Misaki G2P (g2p.rs), Paradee ONNX TTS (tts.rs), STT & mic
│   ├── bionic/                        # Native Unicode Bionic reading engine
│   ├── clipboard/                     # Modifier-safe synthetic Ctrl+C selection capture
│   ├── downloader/                    # Resumable Hugging Face CDN downloader
│   ├── input/                         # WH_KEYBOARD_LL / WH_MOUSE_LL hooks, chords, catalog, injector
│   └── ui/                            # Settings Dashboard, Reader View, Win32 Stop Pill HUD, Tray
├── models/                            # Bundled Paradee 8M quantized ONNX weights & config
├── assets/                            # Embedded Misaki US/GB lexicons, icons & demo media
├── ADHD_Bionic-Reader/                # Chromium & Firefox Bionic Reader browser extensions
├── docs/                              # Architecture specs, EGM audits & archived planning docs
└── legacy/python-v1/                  # Archived Python v1.x reference implementation
```

---

## 🎨 Design & Code Principles

1. **100% Pure-Rust Runtime & Privacy**: Keep runtime text-to-speech, bionic formatting, and hotkeys dependency-free in Rust with zero Python runtime requirements and zero cloud telemetry.
2. **Non-Blocking Event Loop**: Run synthesis, audio playback, clipboard polling, and HTTP downloads off the main `eframe` UI thread.
3. **Lightweight Footprint**: Preserve compact binary/installer sizing (`~18.4 MB`) and clean `cargo test` coverage without display/DLL dependencies in unit tests.

---

## 🧪 Verification Checklist

Before submitting a Pull Request, verify that:
1. All Rust checks pass cleanly:
   ```powershell
   cargo test --verbose
   cargo build --release
   ```
2. Global hotkeys (`Ctrl + Space` / `Mouse 4` Speak Selection, `Ctrl + Shift + X` Stop, `Ctrl + Shift + S` Dashboard, `Alt + B` Bionic, `Alt + R` Reader View) operate cleanly across Notepad and browsers.
3. The floating Stop HUD renders near the cursor during speech and hides on stop/completion.
4. Close-to-tray, `--minimized` startup, single-instance focus handoff, and tray **Exit SpeakThat** work cleanly without zombie processes.

---

## 🚀 Submitting a Pull Request

1. Fork the repository and create a new branch from `main`:
   ```powershell
   git checkout -b feature/my-new-feature
   ```
2. Commit your changes with clear, descriptive commit messages.
3. Push to your fork and open a **Pull Request** targeting `main` with a summary of changes and verification results.

---

## 📄 License
By contributing to SpeakThat, you agree that your contributions will be licensed under the project's [MIT License](LICENSE).
