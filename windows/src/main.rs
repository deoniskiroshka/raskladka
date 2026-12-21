#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    #[cfg(windows)]
    {
        if let Err(error) = raskladka::win::run() {
            raskladka::win::fatal(&error);
        }
    }
    #[cfg(not(windows))]
    {
        eprintln!("Раскладка для Windows собирается только на Windows.");
        std::process::exit(1);
    }
}
