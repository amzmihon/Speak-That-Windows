use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
};

use crate::input::chord::{InputChord, ModifierKey, TriggerMode, TriggerSource};

const RUN_SUBKEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE_NAME: PCWSTR = w!("SpeakThat");

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub tts: TtsSettings,
    pub stt: SttSettings,
    pub bionic: BionicSettings,
    pub shortcuts: ShortcutConfig,
    pub process_blacklist: Vec<String>,
    #[serde(default = "default_true")]
    pub start_with_windows: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BionicSettings {
    pub enabled: bool,
    pub fixation_ratio: f32,
    pub allowed_scripts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TtsSettings {
    pub speed: f32,
    pub volume: f32,
    pub voice_id: String,
    pub auto_resume_after_dictation: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SttSettings {
    pub enabled: bool,
    pub model_installed: bool,
    pub hold_threshold_ms: u64,
    pub audio_ducking_db: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionBinding {
    pub keyboard: InputChord,
    pub mouse: Option<InputChord>,
}

impl ActionBinding {
    pub fn new(keyboard: InputChord, mouse: Option<InputChord>) -> Self {
        Self { keyboard, mouse }
    }

    pub fn matches_keyboard(&self, chord: &InputChord) -> bool {
        self.keyboard.matches(chord)
    }

    pub fn matches_mouse(&self, btn: u32) -> bool {
        if let Some(ref m) = self.mouse {
            matches!(m.trigger, TriggerSource::MouseButton(b) if b == btn)
        } else {
            false
        }
    }

    pub fn mouse_button(&self) -> Option<u32> {
        self.mouse.as_ref().and_then(|m| match m.trigger {
            TriggerSource::MouseButton(b) => Some(b),
            _ => None,
        })
    }

    pub fn mouse_hold_ms(&self) -> u64 {
        self.mouse
            .as_ref()
            .map(|m| match m.trigger_mode {
                TriggerMode::Hold(d) => d.as_millis() as u64,
                _ => 0,
            })
            .unwrap_or(0)
    }
}

pub fn default_stop_speaking() -> ActionBinding {
    ActionBinding::new(
        InputChord::new(
            vec![ModifierKey::Control, ModifierKey::Shift],
            TriggerSource::Key(0x58), // VK_X
            TriggerMode::Press,
        ),
        None,
    )
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShortcutConfig {
    pub speak_selection: ActionBinding,
    #[serde(default = "default_stop_speaking")]
    pub stop_speaking: ActionBinding,
    pub push_to_talk: ActionBinding,
    pub open_home: ActionBinding,
    pub toggle_bionic: ActionBinding,
    pub toggle_reader: ActionBinding,
}

impl ShortcutConfig {
    /// Returns bitmask of bound mouse buttons (bit N = mouse button N)
    pub fn bound_mouse_mask(&self) -> u32 {
        let mut mask = 0u32;
        for b in [
            &self.speak_selection,
            &self.stop_speaking,
            &self.push_to_talk,
            &self.open_home,
            &self.toggle_bionic,
            &self.toggle_reader,
        ] {
            if let Some(btn) = b.mouse_button() {
                if btn < 32 {
                    mask |= 1u32 << btn;
                }
            }
        }
        mask
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            tts: TtsSettings {
                speed: 1.05,
                volume: 1.0,
                voice_id: "bf_isabella".into(),
                auto_resume_after_dictation: false,
            },
            stt: SttSettings {
                enabled: true,
                model_installed: false,
                hold_threshold_ms: 200,
                audio_ducking_db: -24.0,
            },
            bionic: BionicSettings {
                enabled: true,
                fixation_ratio: 0.4,
                allowed_scripts: vec!["Latin".to_string()],
            },
            shortcuts: ShortcutConfig {
                // Speak Selection: Ctrl + Space AND Mouse Button 4 (XButton1)
                speak_selection: ActionBinding::new(
                    InputChord::new(
                        vec![ModifierKey::Control],
                        TriggerSource::Key(0x20), // VK_SPACE
                        TriggerMode::Press,
                    ),
                    Some(InputChord::mouse_hold(4, Duration::from_millis(0))),
                ),
                // Stop Speaking (TTS): Ctrl + Shift + X (optional mouse None)
                stop_speaking: default_stop_speaking(),
                // Push-to-Talk (STT): Ctrl + Shift + D AND Mouse Button 5 (XButton2) click toggle
                push_to_talk: ActionBinding::new(
                    InputChord::new(
                        vec![ModifierKey::Control, ModifierKey::Shift],
                        TriggerSource::Key(0x44), // VK_D
                        TriggerMode::Press,
                    ),
                    Some(InputChord::mouse_hold(5, Duration::from_millis(0))),
                ),
                // Open Home Dashboard: Ctrl + Shift + S (single key also permitted in editor)
                open_home: ActionBinding::new(
                    InputChord::new(
                        vec![ModifierKey::Control, ModifierKey::Shift],
                        TriggerSource::Key(0x53), // VK_S
                        TriggerMode::Press,
                    ),
                    None,
                ),
                // Toggle Bionic Reading: Alt + B
                toggle_bionic: ActionBinding::new(
                    InputChord::new(
                        vec![ModifierKey::Alt],
                        TriggerSource::Key(0x42), // VK_B
                        TriggerMode::Press,
                    ),
                    None,
                ),
                // Toggle Native Reader View: Alt + R
                toggle_reader: ActionBinding::new(
                    InputChord::new(
                        vec![ModifierKey::Alt],
                        TriggerSource::Key(0x52), // VK_R
                        TriggerMode::Press,
                    ),
                    None,
                ),
            },
            process_blacklist: vec![
                "cs2.exe".into(),
                "valorant.exe".into(),
                "dota2.exe".into(),
                "league of legends.exe".into(),
                "blender.exe".into(),
                "acad.exe".into(),
            ],
            start_with_windows: true,
        }
    }
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        let base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("SpeakThat").join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if path.exists() {
            if let Ok(content) = fs::read_to_string(&path) {
                if let Ok(config) = serde_json::from_str::<Self>(&content) {
                    if !content.contains("\"stop_speaking\"")
                        || !content.contains("\"start_with_windows\"")
                    {
                        let _ = config.save();
                    }
                    return config;
                }
            }
        }
        let default_config = Self::default();
        let _ = default_config.save();
        default_config
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path, json).map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Checks whether the `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\SpeakThat` entry exists.
    pub fn is_windows_autostart_enabled() -> bool {
        unsafe {
            let mut hkey = HKEY::default();
            if RegOpenKeyExW(HKEY_CURRENT_USER, RUN_SUBKEY, 0, KEY_QUERY_VALUE, &mut hkey)
                != ERROR_SUCCESS
            {
                return false;
            }
            let exists = RegQueryValueExW(hkey, RUN_VALUE_NAME, None, None, None, None)
                == ERROR_SUCCESS;
            let _ = RegCloseKey(hkey);
            exists
        }
    }

    /// Creates or deletes `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\SpeakThat` for `--minimized`.
    pub fn sync_windows_autostart(enabled: bool) -> Result<(), String> {
        unsafe {
            if enabled {
                let exe = std::env::current_exe()
                    .map_err(|e| format!("Failed to resolve executable path: {e}"))?;
                let cmd = format!("\"{}\" --minimized", exe.display());
                let utf16: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();
                let bytes: Vec<u8> = utf16.iter().flat_map(|u| u.to_le_bytes()).collect();

                let mut hkey = HKEY::default();
                let open_err = RegCreateKeyExW(
                    HKEY_CURRENT_USER,
                    RUN_SUBKEY,
                    0,
                    None,
                    REG_OPTION_NON_VOLATILE,
                    KEY_SET_VALUE,
                    None,
                    &mut hkey,
                    None,
                );
                if open_err != ERROR_SUCCESS {
                    return Err(format!("RegCreateKeyExW failed with {:?}", open_err));
                }

                let set_err =
                    RegSetValueExW(hkey, RUN_VALUE_NAME, 0, REG_SZ, Some(&bytes));
                let _ = RegCloseKey(hkey);
                if set_err != ERROR_SUCCESS {
                    return Err(format!("RegSetValueExW failed with {:?}", set_err));
                }
                Ok(())
            } else {
                let mut hkey = HKEY::default();
                let open_err =
                    RegOpenKeyExW(HKEY_CURRENT_USER, RUN_SUBKEY, 0, KEY_SET_VALUE, &mut hkey);
                if open_err == ERROR_FILE_NOT_FOUND {
                    return Ok(());
                }
                if open_err != ERROR_SUCCESS {
                    return Err(format!("RegOpenKeyExW failed with {:?}", open_err));
                }

                let del_err = RegDeleteValueW(hkey, RUN_VALUE_NAME);
                let _ = RegCloseKey(hkey);
                if del_err != ERROR_SUCCESS && del_err != ERROR_FILE_NOT_FOUND {
                    return Err(format!("RegDeleteValueW failed with {:?}", del_err));
                }
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_config_without_start_with_windows_defaults_true() {
        let mut legacy_val = serde_json::to_value(AppConfig::default()).unwrap();
        legacy_val
            .as_object_mut()
            .unwrap()
            .remove("start_with_windows");
        let parsed: AppConfig = serde_json::from_value(legacy_val).unwrap();
        assert!(parsed.start_with_windows);
    }
}
