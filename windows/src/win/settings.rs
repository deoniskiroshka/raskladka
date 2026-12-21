use windows::core::w;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, WIN32_ERROR};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyW, RegGetValueW, RegSetKeyValueW, HKEY, HKEY_CURRENT_USER, REG_DWORD,
    REG_SZ, RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
};

const RUN_KEY: windows::core::PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const APP_KEY: windows::core::PCWSTR = w!("Software\\Raskladka");
const ENABLED_VALUE: windows::core::PCWSTR = w!("Enabled");
const RUN_VALUE: windows::core::PCWSTR = w!("Raskladka");

pub fn load_enabled() -> bool {
    read_dword(HKEY_CURRENT_USER, APP_KEY, ENABLED_VALUE).unwrap_or(1) != 0
}

pub fn save_enabled(enabled: bool) {
    let _ = write_dword(HKEY_CURRENT_USER, APP_KEY, ENABLED_VALUE, if enabled { 1 } else { 0 });
}

pub fn launch_at_login() -> bool {
    read_sz(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE).is_some()
}

pub fn set_launch_at_login(enabled: bool) -> Result<(), String> {
    if enabled {
        let exe = std::env::current_exe().map_err(|error| error.to_string())?;
        let quoted = format!("\"{}\"", exe.display());
        write_sz(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE, &quoted)
    } else {
        delete_value(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE)
    }
}

fn read_dword(root: HKEY, subkey: windows::core::PCWSTR, name: windows::core::PCWSTR) -> Option<u32> {
    let mut data = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            root,
            subkey,
            name,
            RRF_RT_REG_DWORD,
            None,
            Some((&mut data as *mut u32).cast()),
            Some(&mut size),
        )
    };
    if status == WIN32_ERROR(0) {
        Some(data)
    } else {
        None
    }
}

fn write_dword(
    root: HKEY,
    subkey: windows::core::PCWSTR,
    name: windows::core::PCWSTR,
    value: u32,
) -> Result<(), String> {
    let mut key = HKEY::default();
    unsafe { RegCreateKeyW(root, subkey, &mut key) }
        .ok()
        .map_err(|error| error.to_string())?;
    let bytes = value.to_le_bytes();
    let result = unsafe { RegSetKeyValueW(key, None, name, REG_DWORD.0, Some(bytes.as_ptr().cast()), 4) };
    unsafe {
        let _ = RegCloseKey(key);
    }
    result.ok().map_err(|error| error.to_string())
}

fn read_sz(root: HKEY, subkey: windows::core::PCWSTR, name: windows::core::PCWSTR) -> Option<String> {
    let mut size = 0u32;
    let status = unsafe { RegGetValueW(root, subkey, name, RRF_RT_REG_SZ, None, None, Some(&mut size)) };
    if status != WIN32_ERROR(0) || size < 2 {
        return None;
    }
    let mut buffer = vec![0u16; (size as usize / 2) + 1];
    let mut size = (buffer.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            root,
            subkey,
            name,
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if status != WIN32_ERROR(0) {
        return None;
    }
    let len = buffer.iter().position(|unit| *unit == 0).unwrap_or(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..len]))
}

fn write_sz(
    root: HKEY,
    subkey: windows::core::PCWSTR,
    name: windows::core::PCWSTR,
    value: &str,
) -> Result<(), String> {
    let mut key = HKEY::default();
    unsafe { RegCreateKeyW(root, subkey, &mut key) }
        .ok()
        .map_err(|error| error.to_string())?;
    let mut wide: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = (wide.len() * 2) as u32;
    let result = unsafe {
        RegSetKeyValueW(
            key,
            None,
            name,
            REG_SZ.0,
            Some(wide.as_mut_ptr().cast()),
            bytes,
        )
    };
    unsafe {
        let _ = RegCloseKey(key);
    }
    result.ok().map_err(|error| error.to_string())
}

fn delete_value(root: HKEY, subkey: windows::core::PCWSTR, name: windows::core::PCWSTR) -> Result<(), String> {
    use windows::Win32::System::Registry::{RegDeleteKeyValueW, RegOpenKeyW, KEY_SET_VALUE};
    let mut key = HKEY::default();
    let opened = unsafe { RegOpenKeyW(root, subkey, &mut key) };
    if opened == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    opened.ok().map_err(|error| error.to_string())?;
    let _ = KEY_SET_VALUE;
    let result = unsafe { RegDeleteKeyValueW(root, subkey, name) };
    unsafe {
        let _ = RegCloseKey(key);
    }
    if result == ERROR_FILE_NOT_FOUND || result == WIN32_ERROR(0) {
        Ok(())
    } else {
        Err(format!("не удалось убрать автозапуск: {result:?}"))
    }
}
