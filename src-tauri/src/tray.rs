//! Bandeja do sistema e início com o Windows (T31).

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt;

use crate::db::{store, Db};
use crate::{manager, window};

/// Marca que o início automático já foi configurado uma vez (ligado por padrão).
const AUTOSTART_INITIALIZED: &str = "autostart.initialized";

/// Cria o ícone da bandeja com o menu do dev-bar.
pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let add = MenuItem::with_id(app, "add", "Adicionar repositório…", true, None::<&str>)?;
    let repos = MenuItem::with_id(app, "repos", "Repositórios", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Configurações", true, None::<&str>)?;
    let toggle = MenuItem::with_id(
        app,
        "toggle",
        "Ligar ou desligar a pílula",
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", "Sair do dev-bar", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[
            &add, &repos, &settings, &separator, &toggle, &separator, &quit,
        ],
    )?;

    let mut tray = TrayIconBuilder::with_id("dev-bar")
        .tooltip("dev-bar")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "add" => open_manager(app, "add"),
            "repos" => open_manager(app, "repos"),
            "settings" => open_manager(app, "settings"),
            "toggle" => window::toggle_pill(app),
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;

    enable_autostart_once(app);
    Ok(())
}

fn open_manager(app: &AppHandle, tab: &'static str) {
    // A janela é criada fora da thread do menu, como nos comandos async.
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = manager::open(&app, tab) {
            log::error!("falha ao abrir o cadastro: {e}");
        }
    });
}

/// Liga o início com o Windows na primeira execução do app instalado. Em
/// builds de desenvolvimento não mexe, para não registrar o executável de debug.
fn enable_autostart_once(app: &AppHandle) {
    if cfg!(debug_assertions) {
        return;
    }
    let db = app.state::<Db>();
    let done = db
        .with(|c| store::get_setting(c, AUTOSTART_INITIALIZED))
        .ok()
        .flatten()
        .is_some();
    if done {
        return;
    }
    if let Err(e) = app.autolaunch().enable() {
        log::error!("falha ao ligar o início com o Windows: {e}");
        return;
    }
    let _ = db.with(|c| store::set_setting(c, AUTOSTART_INITIALIZED, "true"));
}

#[tauri::command]
pub fn get_autostart(app: AppHandle) -> Result<bool, String> {
    app.autolaunch().is_enabled().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_autostart(app: AppHandle, enabled: bool) -> Result<(), String> {
    let launcher = app.autolaunch();
    if enabled {
        launcher.enable()
    } else {
        launcher.disable()
    }
    .map_err(|e| e.to_string())
}
