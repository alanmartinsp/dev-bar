//! Troca de contexto: focar ou abrir o editor, abrir o terminal e o
//! Explorador de Arquivos na pasta.

pub mod editor;
pub mod terminal;

use std::path::PathBuf;
use std::time::Instant;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::db::store::{self, StoredStatus};
use crate::db::Db;
use crate::window::{self, Mode};
use crate::{apps, monitor, process, project};

/// Evento com o `SwitchReport` de cada troca.
pub const SWITCHED: &str = "switched";

/// Foca a janela do editor configurado com a pasta do repo ou abre uma nova.
#[tauri::command]
pub fn open_editor(app: AppHandle, path: String) -> Result<editor::Outcome, String> {
    let target = apps::configured_editor(&app)?;
    editor::focus_or_open(&PathBuf::from(path), &target).map_err(|e| e.to_string())
}

/// Abre o Windows Terminal na pasta do repo, na janela nomeada pelo repo, com
/// o shell configurado.
#[tauri::command]
pub fn open_terminal(app: AppHandle, path: String) -> Result<(), String> {
    terminal::open(&PathBuf::from(path), &apps::configured_shell(&app)).map_err(|e| e.to_string())
}

/// Abre a pasta do repo no Explorador de Arquivos.
#[tauri::command]
pub fn open_explorer(path: String) -> Result<(), String> {
    let folder = PathBuf::from(explorer_path(&path));
    if !folder.is_dir() {
        return Err(format!("a pasta não existe: {}", folder.display()));
    }
    process::spawn_detached("explorer.exe", [&folder])
        .map_err(|e| format!("não foi possível abrir o Explorador de Arquivos: {e}"))
}

/// O Explorador não entende `/` como separador e abriria "Documentos".
fn explorer_path(path: &str) -> String {
    path.replace('/', "\\")
}

/// O que o dev-bar fez numa troca de projeto (estado "Trocando").
#[derive(Debug, Clone, Serialize)]
pub struct SwitchReport {
    pub repo_id: i64,
    pub name: String,
    /// Projeto atual antes da troca.
    pub from: Option<String>,
    /// Nome do editor configurado (VS Code, VS Code Insiders...).
    pub editor_label: String,
    pub editor: Option<editor::Outcome>,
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

/// Troca para o repo: traz o editor para frente, registra o projeto atual e
/// mostra o estado "Trocando".
///
/// O terminal não abre automaticamente (fica na ação rápida "Terminal" do
/// trocador). A exceção são repos com "Comandos ao abrir": para eles o
/// terminal abre na pasta e roda os comandos, senão os comandos nunca rodariam.
///
/// Roda enquanto a barra está em primeiro plano (o trocador está aberto), o que
/// permite ao Windows aceitar a troca de foco para o editor.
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
    // e o editor focado logo depois é o que o usuário vê na frente.
    let commands = app
        .state::<Db>()
        .with(|c| store::repo_commands(c, id))
        .unwrap_or_default();
    let terminal_requested = !commands.is_empty();
    let terminal = if terminal_requested && folder.is_dir() {
        match terminal::open_with(&folder, &apps::configured_shell(&app), &commands) {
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
    let chosen = apps::configured_editor(&app);
    let editor_label = chosen
        .as_ref()
        .map(|t| t.label.clone())
        .unwrap_or_else(|_| "Editor".into());
    let editor = match (folder.is_dir(), chosen) {
        (true, Ok(chosen)) => match editor::focus_or_open(&folder, &chosen) {
            Ok(outcome) => Some(outcome),
            Err(e) => {
                errors.push(format!("{editor_label}: {e}"));
                None
            }
        },
        (true, Err(e)) => {
            errors.push(format!("{editor_label}: {e}"));
            None
        }
        (false, _) => None,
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
        editor_label,
        editor,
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

#[cfg(test)]
mod tests {
    use super::explorer_path;

    #[test]
    fn explorador_recebe_barras_do_windows() {
        assert_eq!(explorer_path("D:/Projects/dev-bar"), r"D:\Projects\dev-bar");
        assert_eq!(explorer_path(r"C:\repos\x"), r"C:\repos\x");
    }
}
