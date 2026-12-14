#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
fn main() {
    if let Err(error) = aula_hub::desktop::run() {
        aula_hub::desktop::show_error(&error.to_string());
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("AulaHub is a Windows desktop app.");
}

