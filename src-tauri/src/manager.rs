//! Janela "Cadastro e configurações": repos, grupos e preferências.

use std::path::PathBuf;

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;

use crate::git::inspect::{self, FolderInfo};
use crate::window;

/// Rótulo da janela de cadastro.
pub const MANAGER: &str = "manager";

/// Abre a janela de cadastro (ou traz para frente, se já estiver aberta).
///
/// `tab` escolhe a aba: `repos` (padrão), `settings` ou `add` (abre direto o
/// seletor de pasta para um repositório novo).
pub fn open(app: &AppHandle, tab: &str) -> tauri::Result<()> {
    if let Some(win) = app.get_webview_window(MANAGER) {
        win.unminimize()?;
        win.show()?;
        win.set_focus()?;
        return Ok(());
    }
    let url = format!("index.html?view=manager&tab={tab}");
    WebviewWindowBuilder::new(app, MANAGER, WebviewUrl::App(url.into()))
        .title("dev-bar · Repositórios")
        .inner_size(1120.0, 760.0)
        .min_inner_size(820.0, 560.0)
        .center()
        .focused(true)
        .build()?;
    Ok(())
}

/// Precisa ser `async`: no Windows, criar uma janela dentro de um comando
/// síncrono (que roda na thread principal) trava o app.
#[tauri::command]
pub async fn open_manager(app: AppHandle, tab: Option<String>) -> Result<(), String> {
    window::back_to_pill(&app);
    open(&app, tab.as_deref().unwrap_or("repos")).map_err(|e| e.to_string())
}

/// Seletor de pasta do Windows. `None` quando o usuário cancela.
#[tauri::command]
pub async fn pick_folder(app: AppHandle) -> Result<Option<String>, String> {
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("Escolher a pasta do repositório")
            .blocking_pick_folder()
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(picked
        .and_then(|p| p.into_path().ok())
        .map(|p| p.display().to_string()))
}

/// Valida a pasta escolhida e detecta raiz, remoto e branch padrão.
#[tauri::command]
pub async fn inspect_folder(path: String) -> Result<FolderInfo, String> {
    tauri::async_runtime::spawn_blocking(move || inspect::inspect(&PathBuf::from(path)))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

/// Sem nenhum repo cadastrado (primeira execução), abre o cadastro com o
/// "Adicionar repositório" em destaque.
pub fn open_on_first_run(app: &AppHandle) {
    let empty = app
        .state::<crate::db::Db>()
        .with(crate::db::store::list_repos)
        .map(|repos| repos.is_empty())
        .unwrap_or(false);
    if !empty {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = open(&app, "repos") {
            log::error!("falha ao abrir o cadastro na primeira execução: {e}");
        }
    });
}
