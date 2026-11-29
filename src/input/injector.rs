use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MAPVK_VK_TO_VSC, VIRTUAL_KEY,
    VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN,
};

pub struct TextInjector;

/// Releases any currently held L/R Windows modifier keys via `SendInput`.
/// Returns `true` if at least one modifier key was down and a `KEYEVENTF_KEYUP` batch was injected.
pub fn release_held_modifiers() -> bool {
    const MODS: [(VIRTUAL_KEY, bool); 8] = [
        (VK_LWIN, true),
        (VK_RWIN, true),
        (VK_LMENU, false),
        (VK_RMENU, true),
        (VK_LSHIFT, false),
        (VK_RSHIFT, false),
        (VK_LCONTROL, false),
        (VK_RCONTROL, true),
    ];

    let mut inputs = Vec::new();
    for (vk, extended) in MODS {
        let down = unsafe { (GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000) != 0 };
        if down {
            let scan = unsafe { MapVirtualKeyW(vk.0 as u32, MAPVK_VK_TO_VSC) as u16 };
            let mut flags = KEYEVENTF_KEYUP;
            if extended {
                flags |= KEYEVENTF_EXTENDEDKEY;
            }
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: vk,
                        wScan: scan,
                        dwFlags: flags,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            });
        }
    }

    if inputs.is_empty() {
        return false;
    }

    unsafe {
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
    true
}

impl TextInjector {
    /// Injects text directly into the active Windows window using `SendInput`
    /// with `KEYEVENTF_UNICODE`, releasing held modifier keys first so injected
    /// characters never trigger stray application shortcuts.
    pub fn inject_text(text: &str) -> Result<(), String> {
        if text.is_empty() {
            return Ok(());
        }

        if release_held_modifiers() {
            std::thread::sleep(std::time::Duration::from_millis(15));
        }

        let mut inputs = Vec::new();

        for ch in text.chars() {
            let mut utf16_buf = [0u16; 2];
            let encoded = ch.encode_utf16(&mut utf16_buf);

            for &unit in encoded.iter() {
                // Key Down Event
                inputs.push(INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: Default::default(),
                            wScan: unit,
                            dwFlags: KEYEVENTF_UNICODE,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                });

                // Key Up Event
                inputs.push(INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: Default::default(),
                            wScan: unit,
                            dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                });
            }
        }

        if inputs.is_empty() {
            return Ok(());
        }

        let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };

        if sent != inputs.len() as u32 {
            return Err(format!(
                "Failed to inject full text: sent {} of {} input events",
                sent,
                inputs.len()
            ));
        }

        Ok(())
    }
}
