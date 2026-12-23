//! NewAstro desktop executable.

// Windows: no console window behind the app in release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> eframe::Result<()> {
    newastro_app::run_desktop()
}
