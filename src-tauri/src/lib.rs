//! Núcleo do dev-bar.
//!
//! A interface (React no WebView2) só desenha; todo o trabalho real acontece
//! aqui, exposto por comandos IPC e devolvido por eventos.

mod actions;
mod apps;
mod db;
mod diagnostics;
mod git;
mod manager;
mod monitor;
mod process;
mod project;
mod shortcuts;
mod switcher;
mod tray;
mod updates;
mod window;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Precisa ser o primeiro plugin: abrir o app de novo só traz a janela
        // de cadastro, sem criar uma segunda barra.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = manager::open(&app, "repos") {
                    log::error!("falha ao abrir o cadastro: {e}");
                }
            });
        }))
        .plugin(shortcuts::plugin())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .setup(|app| {
            db::setup(app.handle())?;
            app.manage(actions::SyncState::default());
            monitor::setup(app.handle());
            window::setup(app.handle())?;
            shortcuts::setup(app.handle());
            tray::setup(app.handle())?;
            updates::setup(app.handle());
            manager::open_on_first_run(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            window::set_island_size,
            window::close_switcher,
            window::set_island_mode,
            window::start_island_drag,
            shortcuts::set_shortcut,
            window::island_status,
            switcher::open_editor,
            switcher::open_terminal,
            switcher::open_explorer,
            apps::list_apps,
            apps::pick_program,
            switcher::switch_repo,
            db::commands::list_repos,
            db::commands::create_repo,
            db::commands::update_repo,
            db::commands::set_pinned,
            db::commands::delete_repo,
            db::commands::get_repo_commands,
            db::commands::set_repo_commands,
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
            actions::sync_repo,
            actions::open_repo_page,
            monitor::list_statuses,
            monitor::refresh_repo,
            monitor::preview_cron,
            project::current_project,
            project::switcher_data,
            updates::update_status,
            updates::check_updates,
            updates::install_update,
            tray::get_autostart,
            tray::set_autostart,
            diagnostics::frontend_log,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o dev-bar");
}
