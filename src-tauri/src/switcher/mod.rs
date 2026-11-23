//! Troca de contexto: focar ou abrir o VS Code e abrir o terminal na pasta.

pub mod terminal;
pub mod vscode;

use std::path::PathBuf;
use std::time::Instant;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::db::store::{self, StoredStatus};
use crate::db::Db;
use crate::window::{self, Mode};
use crate::{monitor, project};

/// Evento com o `SwitchReport` de cada troca.
pub const SWITCHED: &str = "switched";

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

/// O que o dev-bar fez numa troca de projeto (estado "Trocando").
#[derive(Debug, Clone, Serialize)]
pub struct SwitchReport {
    pub repo_id: i64,
    pub name: String,
    /// Projeto atual antes da troca.
    pub from: Option<String>,
    pub vscode: Option<vscode::Outcome>,
    /// O terminal só abre na troca quando o repo tem "Comandos ao abrir".
    pub terminal_requested: bool,
    /// Nome da janela do Windows Terminal, se abriu.
    pub terminal: Option<String>,
    /// Status do repo novo (recalculado na troca, sem fetch).
    pub status: Option<StoredStatus>,
    pub default_branch: String,
    pub errors: Vec<String>,
    pub elapsed_ms: u64,
}

/// Troca para o repo: traz o VS Code para frente, registra o projeto atual e
/// mostra o estado "Trocando".
///
/// O terminal não abre automaticamente (fica na ação rápida "Terminal" do
/// trocador). A exceção são repos com "Comandos ao abrir": para eles o
/// terminal abre na pasta e roda os comandos, senão os comandos nunca rodariam.
///
/// Roda enquanto a ilha está em primeiro plano (o trocador está aberto), o que
/// permite ao Windows aceitar a troca de foco para o VS Code.
#[tauri::command]
pub fn switch_repo(app: AppHandle, id: i64) -> Result<SwitchReport, String> {
    let start = Instant::now();
    let target = project::by_id(&app, id).ok_or("repositório não encontrado")?;
    let from = project::current(&app)
        .filter(|p| p.repo.id != id)
        .map(|p| p.repo.name);
    let folder = PathBuf::from(&target.repo.path);
    let mut errors = Vec::new();

    if !folder.is_dir() {
        errors.push(format!("a pasta {} não existe mais", folder.display()));
    }

    // Com comandos, o terminal abre primeiro: o `wt` abre de forma assíncrona,
    // e o VS Code focado logo depois é o que o usuário vê na frente.
    let commands = app
        .state::<Db>()
        .with(|c| store::repo_commands(c, id))
        .unwrap_or_default();
    let terminal_requested = !commands.is_empty();
    let terminal = if terminal_requested && folder.is_dir() {
        match terminal::open_with(&folder, &commands) {
            Ok(()) => Some(terminal::window_name(
                &folder.file_name().unwrap_or_default().to_string_lossy(),
            )),
            Err(e) => {
                errors.push(format!("Terminal: {e}"));
                None
            }
        }
    } else {
        None
    };
    let vscode = if folder.is_dir() {
        match vscode::focus_or_open(&folder) {
            Ok(outcome) => Some(outcome),
            Err(e) => {
                errors.push(format!("VS Code: {e}"));
                None
            }
        }
    } else {
        None
    };

    if folder.is_dir() {
        project::set_current(&app, id);
    }
    let status = folder
        .is_dir()
        .then(|| monitor::refresh(&app, &target.repo, false));

    let report = SwitchReport {
        repo_id: id,
        name: target.repo.name,
        from,
        vscode,
        terminal_requested,
        terminal,
        status,
        default_branch: target.repo.default_branch,
        errors,
        elapsed_ms: start.elapsed().as_millis() as u64,
    };
    eprintln!(
        "[dev-bar] troca para {}: {} ms, erros: {:?}",
        report.name, report.elapsed_ms, report.errors
    );
    if let Err(e) = app.emit(SWITCHED, &report) {
        log::error!("falha ao emitir {SWITCHED}: {e}");
    }
    window::set_mode(&app, Mode::Switching, false);
    Ok(report)
}
