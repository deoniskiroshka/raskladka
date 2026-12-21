use super::hook::{self, Monitor};
use super::inject;
use super::layout::Layouts;
use super::password;
use super::settings;
use super::spellcheck::SystemSpellcheck;
use super::tray::{self, Tray};
use crate::core::{Detector, SessionEffect, TypingSession};
use std::cell::{Cell, RefCell};
use std::sync::Arc;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, MessageBoxW, PostQuitMessage,
    RegisterClassW, TranslateMessage, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, MB_ICONERROR,
    MB_ICONINFORMATION, MB_OK, MSG, WM_APP, WM_COMMAND, WM_DESTROY, WM_RBUTTONUP, WM_LBUTTONUP,
    WNDCLASSW, WS_OVERLAPPED,
};

const WM_APPLY: u32 = WM_APP + 2;
const CLASS_NAME: PCWSTR = w!("RaskladkaTrayWindow");

thread_local! {
    static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) };
    static ENABLED: Cell<bool> = const { Cell::new(true) };
}

pub fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--check") {
        return run_check(args.get(2).map(String::as_str).unwrap_or(""));
    }

    password::init_com();
    ensure_single_instance()?;

    let spell = Arc::new(SystemSpellcheck::new());
    let (english, russian) = spell.callbacks();
    let detector = Detector::bundled_with_spellcheck(english, russian);
    let _spell = spell;
    let enabled = settings::load_enabled();
    ENABLED.with(|flag| flag.set(enabled));

    let hwnd = create_window()?;
    let mut tray = Tray::new(hwnd);
    tray.add(enabled)?;
    TRAY.with(|slot| *slot.borrow_mut() = Some(tray));

    hook::install(Monitor {
        session: TypingSession::new(detector),
        layouts: Layouts::default(),
        enabled,
    })?;

    unsafe {
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).into() {
            if message.message == tray::WM_TRAY {
                handle_tray(message.lParam);
                continue;
            }
            if message.message == WM_APPLY {
                apply_pending();
                continue;
            }
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }

    hook::uninstall();
    TRAY.with(|slot| {
        if let Some(tray) = slot.borrow_mut().as_mut() {
            tray.remove();
        }
    });
    Ok(())
}

pub fn fatal(error: &str) {
    let text = wide(error);
    unsafe {
        let _ = MessageBoxW(None, PCWSTR(text.as_ptr()), w!("Раскладка"), MB_OK | MB_ICONERROR);
    }
}

fn run_check(word: &str) -> Result<(), String> {
    attach_console();
    let detector = Detector::bundled();
    match detector.correction(word) {
        Some(fixed) => println!("{word} -> {fixed}"),
        None => println!("{word} -> без изменений"),
    }
    Ok(())
}

fn ensure_single_instance() -> Result<(), String> {
    unsafe {
        let handle = CreateMutexW(None, true, w!("Local\\RaskladkaWindows"))
            .map_err(|error| error.to_string())?;
        if windows::Win32::Foundation::GetLastError()
            == windows::Win32::Foundation::ERROR_ALREADY_EXISTS
        {
            let _ = handle;
            return Err("Раскладка уже запущена. Ищите значок в области уведомлений.".into());
        }
        let _ = handle;
    }
    Ok(())
}

fn create_window() -> Result<HWND, String> {
    unsafe {
        let instance = GetModuleHandleW(None).map_err(|error| error.to_string())?;
        let class = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance.into(),
            lpszClassName: CLASS_NAME,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err("не удалось зарегистрировать окно трея".into());
        }
        CreateWindowExW(
            Default::default(),
            CLASS_NAME,
            w!("Раскладка"),
            WS_OVERLAPPED,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            None,
            None,
            Some(instance.into()),
            None,
        )
        .map_err(|error| error.to_string())
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_COMMAND => {
            handle_command(wparam.0 & 0xFFFF);
            LRESULT(0)
        }
        tray::WM_TRAY => {
            handle_tray(lparam);
            LRESULT(0)
        }
        WM_APPLY => {
            apply_pending();
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

fn handle_tray(lparam: LPARAM) {
    let event = lparam.0 as u32;
    if event == WM_RBUTTONUP || event == WM_LBUTTONUP {
        TRAY.with(|slot| {
            if let Some(tray) = slot.borrow().as_ref() {
                tray.show_menu(ENABLED.with(Cell::get));
            }
        });
    }
}

fn handle_command(id: usize) {
    match id {
        tray::ID_ENABLED => {
            let enabled = ENABLED.with(|flag| {
                let next = !flag.get();
                flag.set(next);
                next
            });
            settings::save_enabled(enabled);
            hook::set_enabled(enabled);
            TRAY.with(|slot| {
                if let Some(tray) = slot.borrow().as_ref() {
                    tray.update(enabled);
                }
            });
        }
        tray::ID_UNDO => {
            if let Some(effect) = hook::menu_undo() {
                apply_effect(effect, None);
            }
        }
        tray::ID_LOGIN => {
            let enable = !settings::launch_at_login();
            if let Err(error) = settings::set_launch_at_login(enable) {
                let text = wide(&error);
                unsafe {
                    let _ = MessageBoxW(
                        None,
                        PCWSTR(text.as_ptr()),
                        w!("Раскладка"),
                        MB_OK | MB_ICONERROR,
                    );
                }
            }
        }
        tray::ID_QUIT => unsafe {
            PostQuitMessage(0);
        },
        _ => {}
    }
}

fn apply_pending() {
    let Some(pending) = hook::take_pending() else {
        return;
    };
    apply_effect(pending.effect, pending.replay);
}

fn apply_effect(effect: SessionEffect, replay: Option<char>) {
    match effect {
        SessionEffect::None => {}
        SessionEffect::Replace {
            delete_count,
            insert,
            switch_to,
        } => {
            inject::replace_text(delete_count, &insert, replay);
            hook::switch_layout(switch_to);
        }
        SessionEffect::Undo {
            delete_count,
            insert,
            switch_to,
        } => {
            inject::replace_text(delete_count, &insert, None);
            hook::switch_layout(switch_to);
        }
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn attach_console() {
    use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[allow(dead_code)]
fn info(text: &str) {
    let body = wide(text);
    unsafe {
        let _ = MessageBoxW(
            None,
            PCWSTR(body.as_ptr()),
            w!("Раскладка"),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

// Keep the spell checker alive for the process lifetime.
#[allow(dead_code)]
static SPELL_HOLD: MutexHold = MutexHold;

struct MutexHold;
