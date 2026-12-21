use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetGUIThreadInfo, GetWindowLongW, GetWindowThreadProcessId,
    ES_PASSWORD, GUITHREADINFO, GWL_STYLE,
};

pub fn init_com() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
}

pub fn focused_is_password() -> bool {
    win32_password_focus()
}

pub fn focused_is_password_strict() -> bool {
    win32_password_focus() || uia_password_focus()
}

fn win32_password_focus() -> bool {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() {
        return false;
    }
    let thread = unsafe { GetWindowThreadProcessId(hwnd, None) };
    let mut info = GUITHREADINFO {
        cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetGUIThreadInfo(thread, &mut info) }.is_err() {
        return false;
    }
    let focus = info.hwndFocus;
    if focus.0.is_null() {
        return false;
    }
    if !class_is_edit(focus) {
        return false;
    }
    let style = unsafe { GetWindowLongW(focus, GWL_STYLE) } as u32;
    style & ES_PASSWORD as u32 != 0
}

fn class_is_edit(hwnd: HWND) -> bool {
    let mut buffer = [0u16; 64];
    let len = unsafe { GetClassNameW(hwnd, &mut buffer) };
    if len <= 0 {
        return false;
    }
    let name = String::from_utf16_lossy(&buffer[..len as usize]).to_ascii_lowercase();
    name == "edit" || name.contains("richedit")
}

fn uia_password_focus() -> bool {
    unsafe {
        let automation: IUIAutomation =
            match CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) {
                Ok(value) => value,
                Err(_) => return false,
            };
        let Ok(element) = automation.GetFocusedElement() else {
            return false;
        };
        element
            .CurrentIsPassword()
            .map(|value| value.as_bool())
            .unwrap_or(false)
    }
}
