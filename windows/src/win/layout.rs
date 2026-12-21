use crate::core::Script;
use std::collections::HashMap;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayout, GetKeyboardLayoutList, MapVirtualKeyExW, ToUnicodeEx, HKL, MAPVK_VK_TO_VSC,
    VK_A, VK_Q,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, PostMessageW, WM_INPUTLANGCHANGEREQUEST,
};

const INPUTLANGCHANGE_FORWARD: usize = 0x0002;

#[derive(Default)]
pub struct Layouts {
    preferred: HashMap<Script, isize>,
}

impl Layouts {
    pub fn note_current(&mut self) {
        if let Some(hkl) = current_layout()
            && let Some(script) = script_of(hkl)
        {
            self.preferred.insert(script, hkl.0 as isize);
        }
    }

    pub fn current_allows_fixing(&self) -> bool {
        current_layout().and_then(script_of).is_some()
    }

    pub fn switch_to(&mut self, script: Script) {
        self.note_current();
        let Some(current) = current_layout() else {
            return;
        };
        if script_of(current) == Some(script) {
            return;
        }
        let Some(target) = self.best_layout(script) else {
            return;
        };
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.0.is_null() {
            return;
        }
        unsafe {
            let _ = PostMessageW(
                Some(hwnd),
                WM_INPUTLANGCHANGEREQUEST,
                WPARAM(INPUTLANGCHANGE_FORWARD),
                LPARAM(target.0 as isize),
            );
        }
    }

    fn best_layout(&self, script: Script) -> Option<HKL> {
        let layouts = installed_layouts();
        if let Some(remembered) = self.preferred.get(&script).copied()
            && let Some(found) = layouts
                .iter()
                .copied()
                .find(|hkl| hkl.0 as isize == remembered)
            && script_of(found) == Some(script)
        {
            return Some(found);
        }
        layouts.into_iter().find(|hkl| script_of(*hkl) == Some(script))
    }
}

pub fn current_layout() -> Option<HKL> {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() {
        return None;
    }
    let thread = unsafe { GetWindowThreadProcessId(hwnd, None) };
    let hkl = unsafe { GetKeyboardLayout(thread) };
    if hkl.0.is_null() {
        None
    } else {
        Some(hkl)
    }
}

pub fn script_of(hkl: HKL) -> Option<Script> {
    let q = translate(hkl, VK_Q.0 as u32)?;
    let a = translate(hkl, VK_A.0 as u32)?;
    if q.eq_ignore_ascii_case(&'q') && a.eq_ignore_ascii_case(&'a') {
        return Some(Script::English);
    }
    if (q == 'й' || q == 'Й') && (a == 'ф' || a == 'Ф') {
        return Some(Script::Russian);
    }
    None
}

fn installed_layouts() -> Vec<HKL> {
    let count = unsafe { GetKeyboardLayoutList(None) };
    if count <= 0 {
        return Vec::new();
    }
    let mut list = vec![HKL::default(); count as usize];
    let written = unsafe { GetKeyboardLayoutList(Some(&mut list)) };
    list.truncate(written.max(0) as usize);
    list
}

fn translate(hkl: HKL, vk: u32) -> Option<char> {
    let scan = unsafe { MapVirtualKeyExW(vk, MAPVK_VK_TO_VSC, Some(hkl)) };
    let state = [0u8; 256];
    let mut buffer = [0u16; 8];
    let written = unsafe { ToUnicodeEx(vk, scan, &state, &mut buffer, 4, Some(hkl)) };
    if written <= 0 {
        return None;
    }
    char::decode_utf16(buffer[..written as usize].iter().copied())
        .next()
        .and_then(Result::ok)
}

#[allow(dead_code)]
fn _hwnd_marker(_: HWND) {}
