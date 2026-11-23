//! Ações git disparadas pela ilha (marco 4): Pull no projeto atual (T24).

use std::path::PathBuf;

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::db::store::{self, StoredStatus};
use crate::db::Db;
use crate::git::pull;
use crate::monitor;

#[derive(Debug, Serialize)]
pub struct PullResult {
    /// Commits trazidos (0 quando já estava em dia).
    pub commits: u32,
    pub status: StoredStatus,
}

/// Pull seguro no repo: só fast-forward, em árvore limpa e na branch padrão.
/// Atualiza o status ao terminar, tenha dado certo ou não.
#[tauri::command]
pub async fn pull_repo(app: AppHandle, id: i64) -> Result<PullResult, String> {
    let repo = app
        .state::<Db>()
        .with(|c| store::get_repo(c, id))
        .map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        let result = pull::pull(&PathBuf::from(&repo.path), &repo.default_branch);
        // Depois do pull o fetch já foi feito: o status é recalculado sem buscar.
        let status = monitor::refresh(&app, &repo, false);
        result
            .map(|p| PullResult {
                commits: p.commits,
                status,
            })
            .map_err(|blocked| blocked.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
