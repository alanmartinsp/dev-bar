//! Bandeja do sistema e início com o Windows (T31).

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt;

use crate::db::{store, Db};
use crate::{manager, window};

/// Escolha do usuário para o início com o Windows ("true"/"false"). Sem valor,
/// vale ligado.
const AUTOSTART_ENABLED: &str = "autostart.enabled";

/// Cria o ícone da bandeja com o menu do dev-bar.
pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let add = MenuItem::with_id(app, "add", "Adicionar repositório…", true, None::<&str>)?;
    let repos = MenuItem::with_id(app, "repos", "Repositórios", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Configurações", true, None::<&str>)?;
    let toggle = MenuItem::with_id(
        app,
        "toggle",
        "Ligar ou desligar a barra",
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

    sync_autostart(app);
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

/// Garante o início com o Windows conforme a escolha salva (ligado por padrão).
///
/// Roda a cada abertura: a atualização reinstala o app e o instalador apaga a
/// entrada de inicialização do Windows, então ela é recriada aqui. Em builds de
/// desenvolvimento não mexe, para não registrar o executável de debug.
fn sync_autostart(app: &AppHandle) {
    if cfg!(debug_assertions) {
        return;
    }
    let wanted = app
        .state::<Db>()
        .with(|c| store::get_setting(c, AUTOSTART_ENABLED))
        .ok()
        .flatten()
        .map_or(true, |v| v != "false");
    if !wanted {
        return;
    }
    let launcher = app.autolaunch();
    if launcher.is_enabled().unwrap_or(false) {
        return;
    }
    if let Err(e) = launcher.enable() {
        log::error!("falha ao ligar o início com o Windows: {e}");
    }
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
    .map_err(|e| e.to_string())?;
    let value = if enabled { "true" } else { "false" };
    app.state::<Db>()
        .with(|c| store::set_setting(c, AUTOSTART_ENABLED, value))
        .map_err(|e| e.to_string())
}
