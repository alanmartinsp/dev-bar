//! Troca de contexto: focar ou abrir o VS Code e abrir o terminal na pasta.

pub mod dev_repos;
pub mod terminal;
pub mod vscode;

use std::path::PathBuf;
use std::time::Instant;

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::db::{store, Db};
use crate::{project, window};

/// Foca a janela do VS Code com a pasta do repo ou abre uma nova.
#[tauri::command]
pub fn open_vscode(path: String) -> Result<vscode::Outcome, String> {
    vscode::focus_or_open(&PathBuf::from(path)).map_err(|e| e.to_string())
}

/// Abre o Windows Terminal na pasta do repo, na janela nomeada pelo repo.
#[tauri::command]
pub fn open_terminal(path: String) -> Result<(), String> {
    terminal::open(&PathBuf::from(path)).map_err(|e| e.to_string())
}

/// Resultado de uma troca de projeto, com o tempo gasto no núcleo.
#[derive(Debug, Serialize)]
pub struct SwitchReport {
    pub name: String,
    pub vscode: Option<vscode::Outcome>,
    pub errors: Vec<String>,
    pub elapsed_ms: u64,
}

/// Troca para o repo: abre o terminal na pasta e traz o VS Code para frente.
///
/// Roda enquanto a ilha está em primeiro plano (o trocador está aberto), o que
/// permite ao Windows aceitar a troca de foco para o VS Code.
#[tauri::command]
pub fn switch_to(app: AppHandle, path: String) -> SwitchReport {
    let start = Instant::now();
    let folder = PathBuf::from(&path);
    let name = folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or(path);
    let mut errors = Vec::new();

    // O terminal primeiro: o `wt` abre de forma assíncrona, e o VS Code
    // focado logo depois é o que o usuário vê na frente.
    if let Err(e) = terminal::open(&folder) {
        errors.push(e.to_string());
    }
    let vscode = match vscode::focus_or_open(&folder) {
        Ok(outcome) => Some(outcome),
        Err(e) => {
            errors.push(e.to_string());
            None
        }
    };

    window::back_to_pill(&app);

    // Repo cadastrado vira o projeto atual (o trocador provisório ainda usa caminhos).
    let registered = app
        .state::<Db>()
        .with(store::list_repos)
        .unwrap_or_default()
        .into_iter()
        .find(|r| folder == std::path::Path::new(&r.path));
    if let Some(repo) = registered {
        project::set_current(&app, repo.id);
    }

    let report = SwitchReport {
        name,
        vscode,
        errors,
        elapsed_ms: start.elapsed().as_millis() as u64,
    };
    eprintln!("[dev-bar] troca: {report:?}");
    report
}
