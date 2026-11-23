//! Troca de contexto: focar ou abrir o VS Code e abrir o terminal na pasta.

pub mod vscode;

use std::path::PathBuf;

/// Foca a janela do VS Code com a pasta do repo ou abre uma nova.
#[tauri::command]
pub fn open_vscode(path: String) -> Result<vscode::Outcome, String> {
    vscode::focus_or_open(&PathBuf::from(path)).map_err(|e| e.to_string())
}
