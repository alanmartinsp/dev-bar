//! Núcleo do dev-bar.
//!
//! A interface (React no WebView2) só desenha; todo o trabalho real acontece
//! aqui, exposto por comandos IPC e devolvido por eventos.

mod db;
mod git;
mod process;
mod switcher;
mod window;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(window::shortcut_plugin())
        .setup(|app| {
            db::setup(app.handle())?;
            window::setup(app.handle())?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            window::set_island_size,
            window::close_switcher,
            window::island_status,
            switcher::open_vscode,
            switcher::open_terminal,
            switcher::switch_to,
            switcher::dev_repos::dev_repos,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o dev-bar");
}
