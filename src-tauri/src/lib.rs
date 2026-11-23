//! Núcleo do dev-bar.
//!
//! A interface (React no WebView2) só desenha; todo o trabalho real acontece
//! aqui, exposto por comandos IPC e devolvido por eventos.

mod actions;
mod db;
mod diagnostics;
mod git;
mod manager;
mod monitor;
mod process;
mod project;
mod shortcuts;
mod switcher;
mod window;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(shortcuts::plugin())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            db::setup(app.handle())?;
            app.manage(actions::SyncState::default());
            monitor::setup(app.handle());
            window::setup(app.handle())?;
            shortcuts::setup(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            window::set_island_size,
            window::close_switcher,
            window::set_island_mode,
            shortcuts::set_shortcut,
            window::island_status,
            switcher::open_vscode,
            switcher::open_terminal,
            switcher::switch_repo,
            db::commands::list_repos,
            db::commands::create_repo,
            db::commands::update_repo,
            db::commands::set_pinned,
            db::commands::delete_repo,
            db::commands::list_groups,
            db::commands::create_group,
            db::commands::rename_group,
            db::commands::delete_group,
            db::commands::get_settings,
            db::commands::set_setting,
            manager::open_manager,
            manager::pick_folder,
            manager::inspect_folder,
            actions::pull_repo,
            actions::sync_all,
            actions::open_repo_page,
            monitor::list_statuses,
            monitor::refresh_repo,
            monitor::preview_cron,
            project::current_project,
            project::switcher_data,
            diagnostics::frontend_log,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o dev-bar");
}
