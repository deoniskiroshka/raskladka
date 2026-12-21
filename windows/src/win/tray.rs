use super::hook;
use super::settings;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, LoadIconW, PostMessageW,
    SetForegroundWindow, TrackPopupMenu, HICON, HMENU, IDI_APPLICATION, MF_CHECKED, MF_GRAYED,
    MF_SEPARATOR, MF_STRING, MF_UNCHECKED, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RIGHTBUTTON,
    WM_APP, WM_NULL,
};

pub const WM_TRAY: u32 = WM_APP + 1;
pub const ID_ENABLED: usize = 1001;
pub const ID_UNDO: usize = 1002;
pub const ID_LOGIN: usize = 1003;
pub const ID_QUIT: usize = 1004;

pub struct Tray {
    hwnd: HWND,
    icon: HICON,
    added: bool,
}

impl Tray {
    pub fn new(hwnd: HWND) -> Self {
        let icon = unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap_or_default();
        let icon = load_app_icon().unwrap_or(icon);
        Self {
            hwnd,
            icon,
            added: false,
        }
    }

    pub fn add(&mut self, enabled: bool) -> Result<(), String> {
        let data = self.data(enabled);
        let added = unsafe { Shell_NotifyIconW(NIM_ADD, &data) };
        if !added.as_bool() {
            return Err("не удалось показать значок в области уведомлений".into());
        }
        self.added = true;
        Ok(())
    }

    pub fn update(&self, enabled: bool) {
        if !self.added {
            return;
        }
        let data = self.data(enabled);
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
        }
    }

    pub fn remove(&mut self) {
        if !self.added {
            return;
        }
        let data = self.data(true);
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &data);
        }
        self.added = false;
    }

    pub fn show_menu(&self, enabled: bool) {
        unsafe {
            let menu = CreatePopupMenu().unwrap_or_default();
            if menu.is_invalid() {
                return;
            }
            let enabled_flags = MF_STRING | if enabled { MF_CHECKED } else { MF_UNCHECKED };
            let _ = AppendMenuW(menu, enabled_flags, ID_ENABLED, w!("Включена"));
            let undo_flags = MF_STRING | if hook::can_undo() { MF_UNCHECKED } else { MF_GRAYED };
            let _ = AppendMenuW(menu, undo_flags, ID_UNDO, w!("Отменить последнюю замену"));
            let login_flags = MF_STRING
                | if settings::launch_at_login() {
                    MF_CHECKED
                } else {
                    MF_UNCHECKED
                };
            let _ = AppendMenuW(menu, login_flags, ID_LOGIN, w!("Запускать при входе"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let status = if hook_running() {
                w!("Перехват: активен")
            } else {
                w!("Перехват: не активен")
            };
            let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, status);
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu, MF_STRING, ID_QUIT, w!("Выйти"));

            let mut point = POINT::default();
            let _ = GetCursorPos(&mut point);
            let _ = SetForegroundWindow(self.hwnd);
            let _ = TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_LEFTALIGN,
                point.x,
                point.y,
                Some(0),
                self.hwnd,
                None,
            );
            let _ = PostMessageW(Some(self.hwnd), WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(menu);
        }
    }

    fn data(&self, enabled: bool) -> NOTIFYICONDATAW {
        let mut data = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAY,
            hIcon: self.icon,
            ..Default::default()
        };
        let tip = if enabled {
            "Раскладка"
        } else {
            "Раскладка — пауза"
        };
        for (index, unit) in tip.encode_utf16().chain(std::iter::once(0)).enumerate() {
            if index >= data.szTip.len() {
                break;
            }
            data.szTip[index] = unit;
        }
        data
    }
}

fn load_app_icon() -> Option<HICON> {
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{LoadImageW, IMAGE_ICON, LR_DEFAULTCOLOR};
    let module = unsafe { GetModuleHandleW(None) }.ok()?;
    // Resource ID 1 is an integer packed into a pointer, not a real address.
    let resource_id = PCWSTR(std::ptr::without_provenance(1));
    let handle = unsafe {
        LoadImageW(
            Some(module.into()),
            resource_id,
            IMAGE_ICON,
            16,
            16,
            LR_DEFAULTCOLOR,
        )
    }
    .ok()?;
    Some(HICON(handle.0))
}

fn hook_running() -> bool {
    true
}

#[allow(dead_code)]
fn _menu_marker(_: HMENU, _: LRESULT) {}
