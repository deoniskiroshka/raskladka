use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE,
    VIRTUAL_KEY, VK_BACK, VK_RETURN, VK_SPACE, VK_TAB,
};

pub const MAGIC: usize = 0x5241_534B;

pub fn replace_text(delete_count: usize, insert: &str, replay: Option<char>) {
    let mut inputs = Vec::new();
    for _ in 0..delete_count {
        push_vk(&mut inputs, VK_BACK);
    }
    for character in insert.chars() {
        push_unicode(&mut inputs, character);
    }
    if let Some(separator) = replay {
        match separator {
            ' ' => push_vk(&mut inputs, VK_SPACE),
            '\t' => push_vk(&mut inputs, VK_TAB),
            '\n' | '\r' => push_vk(&mut inputs, VK_RETURN),
            other => push_unicode(&mut inputs, other),
        }
    }
    send(&inputs);
}

fn push_vk(inputs: &mut Vec<INPUT>, key: VIRTUAL_KEY) {
    inputs.push(keyboard_input(key, 0, Default::default()));
    inputs.push(keyboard_input(key, 0, KEYEVENTF_KEYUP));
}

fn push_unicode(inputs: &mut Vec<INPUT>, character: char) {
    let mut units = [0u16; 2];
    for unit in character.encode_utf16(&mut units) {
        inputs.push(keyboard_input(VIRTUAL_KEY(0), *unit, KEYEVENTF_UNICODE));
        inputs.push(keyboard_input(
            VIRTUAL_KEY(0),
            *unit,
            KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
        ));
    }
}

fn keyboard_input(
    vk: VIRTUAL_KEY,
    scan: u16,
    flags: windows::Win32::UI::Input::KeyboardAndMouse::KEYBD_EVENT_FLAGS,
) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: MAGIC,
            },
        },
    }
}

fn send(inputs: &[INPUT]) {
    if inputs.is_empty() {
        return;
    }
    unsafe {
        SendInput(inputs, std::mem::size_of::<INPUT>() as i32);
    }
}
