//! Lista provisória de repos para validar a prova técnica (T07).
//!
//! Antes do cadastro em SQLite (marco 2), os repos vêm de um arquivo texto
//! com um caminho por linha em `<config do app>/dev-repos.txt`. Linhas vazias
//! e linhas começando com `#` são ignoradas.

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager};

pub const FILE_NAME: &str = "dev-repos.txt";

#[derive(Debug, Serialize, PartialEq)]
pub struct DevRepo {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Serialize)]
pub struct DevRepos {
    /// Caminho do arquivo, para a interface mostrar onde configurar.
    pub file: String,
    pub repos: Vec<DevRepo>,
}

#[tauri::command]
pub fn dev_repos(app: AppHandle) -> Result<DevRepos, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    let file = dir.join(FILE_NAME);
    let repos = match std::fs::read_to_string(&file) {
        Ok(text) => parse(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(format!("erro ao ler {}: {e}", file.display())),
    };
    Ok(DevRepos {
        file: file.display().to_string(),
        repos,
    })
}

fn parse(text: &str) -> Vec<DevRepo> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|line| {
            let path = PathBuf::from(line);
            DevRepo {
                name: name_of(&path).unwrap_or_else(|| line.to_string()),
                path: line.to_string(),
            }
        })
        .collect()
}

fn name_of(path: &Path) -> Option<String> {
    path.file_name().map(|n| n.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_um_caminho_por_linha() {
        let repos = parse("# repos de teste\nC:\\repos\\crm-api\n\n  D:\\x\\heartbeat-lambda  \n");
        assert_eq!(
            repos,
            vec![
                DevRepo {
                    name: "crm-api".into(),
                    path: "C:\\repos\\crm-api".into()
                },
                DevRepo {
                    name: "heartbeat-lambda".into(),
                    path: "D:\\x\\heartbeat-lambda".into()
                },
            ]
        );
    }
}
