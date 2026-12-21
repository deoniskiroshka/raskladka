use super::inject::MAGIC;
use super::layout::{current_layout, Layouts};
use super::password;
use crate::core::layout_map::KeyRole;
use crate::core::{SessionEffect, SessionInput, TypingSession};
use std::cell::RefCell;
use std::sync::Mutex;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, MapVirtualKeyExW, ToUnicodeEx, VIRTUAL_KEY, VK_BACK, VK_CAPITAL,
    VK_CONTROL, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_LMENU, VK_LWIN, VK_MENU, VK_NEXT,
    VK_PRIOR, VK_RETURN, VK_RIGHT, VK_RMENU, VK_RWIN, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, SetWindowsHookExW, UnhookWindowsHookEx, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT,
    LLKHF_INJECTED, MSLLHOOKSTRUCT, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_LBUTTONDOWN,
    WM_MBUTTONDOWN, WM_RBUTTONDOWN, WM_SYSKEYDOWN, WM_XBUTTONDOWN,
};

pub struct Monitor {
    pub session: TypingSession,
    pub layouts: Layouts,
    pub enabled: bool,
}

static MONITOR: Mutex<Option<Monitor>> = Mutex::new(None);

thread_local! {
    static KEYBOARD_HOOK: RefCell<HHOOK> = const { RefCell::new(HHOOK(std::ptr::null_mut())) };
    static MOUSE_HOOK: RefCell<HHOOK> = const { RefCell::new(HHOOK(std::ptr::null_mut())) };
}

#[derive(Clone)]
pub struct PendingApply {
    pub effect: SessionEffect,
    pub replay: Option<char>,
}

static PENDING: Mutex<Option<PendingApply>> = Mutex::new(None);

pub fn install(monitor: Monitor) -> Result<(), String> {
    *MONITOR.lock().unwrap() = Some(monitor);
    unsafe {
        let keyboard = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), None, 0)
            .map_err(|error| format!("не удалось включить перехват клавиатуры: {error}"))?;
        let mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), None, 0)
            .map_err(|error| format!("не удалось включить перехват мыши: {error}"))?;
        KEYBOARD_HOOK.with(|hook| *hook.borrow_mut() = keyboard);
        MOUSE_HOOK.with(|hook| *hook.borrow_mut() = mouse);
    }
    Ok(())
}

pub fn uninstall() {
    KEYBOARD_HOOK.with(|hook| {
        let current = *hook.borrow();
        if !current.is_invalid() {
            unsafe {
                let _ = UnhookWindowsHookEx(current);
            }
            *hook.borrow_mut() = HHOOK(std::ptr::null_mut());
        }
    });
    MOUSE_HOOK.with(|hook| {
        let current = *hook.borrow();
        if !current.is_invalid() {
            unsafe {
                let _ = UnhookWindowsHookEx(current);
            }
            *hook.borrow_mut() = HHOOK(std::ptr::null_mut());
        }
    });
    *MONITOR.lock().unwrap() = None;
}

pub fn set_enabled(enabled: bool) {
    if let Some(monitor) = MONITOR.lock().unwrap().as_mut() {
        monitor.enabled = enabled;
        if !enabled {
            monitor.session.reset();
        }
    }
}

pub fn can_undo() -> bool {
    MONITOR
        .lock()
        .unwrap()
        .as_ref()
        .is_some_and(|monitor| monitor.session.can_undo())
}

pub fn menu_undo() -> Option<SessionEffect> {
    MONITOR
        .lock()
        .unwrap()
        .as_mut()
        .and_then(|monitor| monitor.session.menu_undo())
}

pub fn take_pending() -> Option<PendingApply> {
    PENDING.lock().unwrap().take()
}

pub fn switch_layout(script: crate::core::Script) {
    if let Some(monitor) = MONITOR.lock().unwrap().as_mut() {
        monitor.layouts.switch_to(script);
    }
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let info = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        if info.dwExtraInfo == MAGIC || info.flags.contains(LLKHF_INJECTED) && info.dwExtraInfo == MAGIC
        {
            return unsafe { CallNextHookEx(None, code, wparam, lparam) };
        }
        if info.dwExtraInfo == MAGIC {
            return unsafe { CallNextHookEx(None, code, wparam, lparam) };
        }
        let message = wparam.0 as u32;
        if (message == WM_KEYDOWN || message == WM_SYSKEYDOWN) && handle_keydown(info) {
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let message = wparam.0 as u32;
        if matches!(
            message,
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN
        ) {
            let _info = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
            if let Some(monitor) = MONITOR.lock().unwrap().as_mut() {
                let _ = monitor.session.handle(SessionInput::Cancel);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn handle_keydown(info: &KBDLLHOOKSTRUCT) -> bool {
    if shortcut_held() {
        if let Some(monitor) = MONITOR.lock().unwrap().as_mut() {
            let _ = monitor.session.handle(SessionInput::Cancel);
        }
        return false;
    }

    let vk = VIRTUAL_KEY(info.vkCode as u16);
    if is_navigation(vk) {
        if let Some(monitor) = MONITOR.lock().unwrap().as_mut() {
            let _ = monitor.session.handle(SessionInput::Cancel);
        }
        return false;
    }

    if password::focused_is_password() {
        if let Some(monitor) = MONITOR.lock().unwrap().as_mut() {
            monitor.session.reset();
        }
        return false;
    }

    let mut guard = MONITOR.lock().unwrap();
    let Some(monitor) = guard.as_mut() else {
        return false;
    };
    if !monitor.enabled {
        return false;
    }
    monitor.layouts.note_current();
    if !monitor.layouts.current_allows_fixing() {
        monitor.session.reset();
        return false;
    }

    let Some(input) = interpret(info) else {
        return false;
    };
    let replay = match input {
        SessionInput::Separator(character) => Some(character),
        _ => None,
    };
    let effect = monitor.session.handle(input.clone());
    drop(guard);

    if matches!(effect, SessionEffect::Replace { .. } | SessionEffect::Undo { .. })
        && password::focused_is_password_strict()
    {
        if let Some(monitor) = MONITOR.lock().unwrap().as_mut() {
            monitor.session.reset();
        }
        return false;
    }

    match effect {
        SessionEffect::None => false,
        other => {
            *PENDING.lock().unwrap() = Some(PendingApply {
                effect: other,
                replay,
            });
            post_apply();
            true
        }
    }
}

fn interpret(info: &KBDLLHOOKSTRUCT) -> Option<SessionInput> {
    let vk = VIRTUAL_KEY(info.vkCode as u16);
    if vk == VK_BACK {
        return Some(SessionInput::Backspace);
    }
    if vk == VK_RETURN {
        return Some(SessionInput::Separator('\n'));
    }
    if vk == VK_TAB {
        return Some(SessionInput::Separator('\t'));
    }
    if vk == VK_SPACE {
        return Some(SessionInput::Separator(' '));
    }
    let character = unicode_from_hook(info)?;
    if character == ' ' || character == '\t' || character == '\n' || character == '\r' {
        return Some(SessionInput::Separator(if character == '\r' {
            '\n'
        } else {
            character
        }));
    }
    if KeyRole::is_poison(character) || KeyRole::is_word_character(character) {
        return Some(SessionInput::Character(character));
    }
    Some(SessionInput::Separator(character))
}

fn unicode_from_hook(info: &KBDLLHOOKSTRUCT) -> Option<char> {
    let hkl = current_layout()?;
    let mut state = [0u8; 256];
    if unsafe { GetAsyncKeyState(VK_SHIFT.0 as i32) } < 0 {
        state[VK_SHIFT.0 as usize] = 0x80;
    }
    if unsafe { GetKeyState(VK_CAPITAL.0 as i32) } & 1 != 0 {
        state[VK_CAPITAL.0 as usize] = 0x01;
    }
    let scan = if info.scanCode != 0 {
        info.scanCode
    } else {
        unsafe { MapVirtualKeyExW(info.vkCode, windows::Win32::UI::Input::KeyboardAndMouse::MAPVK_VK_TO_VSC, Some(hkl)) }
    };
    let mut buffer = [0u16; 8];
    let written = unsafe { ToUnicodeEx(info.vkCode, scan, &state, &mut buffer, 4, Some(hkl)) };
    if written <= 0 {
        return None;
    }
    let text = String::from_utf16_lossy(&buffer[..written as usize]);
    let mut chars = text.chars();
    let first = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    Some(first)
}

fn shortcut_held() -> bool {
    key_down(VK_CONTROL) || key_down(VK_MENU) || key_down(VK_LMENU) || key_down(VK_RMENU) || key_down(VK_LWIN) || key_down(VK_RWIN)
}

fn key_down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(key.0 as i32) < 0 }
}

fn is_navigation(vk: VIRTUAL_KEY) -> bool {
    matches!(
        vk,
        VK_ESCAPE | VK_PRIOR | VK_NEXT | VK_END | VK_HOME | VK_LEFT | VK_UP | VK_RIGHT | VK_DOWN
    ) || vk.0 == 0x2E
}

fn post_apply() {
    use windows::core::w;
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_APP};
    unsafe {
        if let Ok(hwnd) = FindWindowW(w!("RaskladkaTrayWindow"), None) {
            let _ = PostMessageW(Some(hwnd), WM_APP + 2, WPARAM(0), LPARAM(0));
        }
    }
}
