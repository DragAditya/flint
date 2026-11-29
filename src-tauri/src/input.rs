//! Synthetic keystrokes for two jobs: paste a clipboard entry into whatever
//! window had focus before Flint, and read the current selection by copying it.

#[cfg(windows)]
fn key(vk: u16, up: bool) -> windows_sys::Win32::UI::Input::KeyboardAndMouse::INPUT {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        KEYBDINPUT, KEYEVENTF_KEYUP, INPUT, INPUT_0, INPUT_KEYBOARD,
    };

    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

#[cfg(windows)]
fn chord(modifier: u16, key_code: u16) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::SendInput;

    let events = [
        key(modifier, false),
        key(key_code, false),
        key(key_code, true),
        key(modifier, true),
    ];
    unsafe {
        SendInput(
            events.len() as u32,
            events.as_ptr(),
            std::mem::size_of::<windows_sys::Win32::UI::Input::KeyboardAndMouse::INPUT>() as i32,
        );
    }
}

#[cfg(windows)]
pub fn send_paste() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_CONTROL, VK_V};
    chord(VK_CONTROL as u16, VK_V as u16);
}

#[cfg(windows)]
pub fn send_copy() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_CONTROL, VK_C};
    chord(VK_CONTROL as u16, VK_C as u16);
}

#[cfg(not(windows))]
pub fn send_paste() {}

#[cfg(not(windows))]
pub fn send_copy() {}
