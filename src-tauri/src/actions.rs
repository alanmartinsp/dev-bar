//! Ações git disparadas pela barra (marco 4): Pull no projeto atual (T24) e
//! "Sincronizar todos" (T25).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::db::store::{self, Repo, StoredStatus};
use crate::db::Db;
use crate::git::pull::{self, Blocked};
use crate::monitor;
use crate::window::{self, Mode};

/// Progresso do "Sincronizar todos": `{ done, total }`.
pub const SYNC_PROGRESS: &str = "sync-progress";
/// Resumo ao fim do "Sincronizar todos" (`SyncSummary`).
pub const SYNC_DONE: &str = "sync-done";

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

/// O que aconteceu com um repo no "Sincronizar todos".
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SyncOutcome {
    Updated {
        commits: u32,
    },
    UpToDate,
    /// Atrasado, mas sem pull seguro (alterado, outra branch, divergente...).
    NeedsYou {
        reason: String,
    },
    Error {
        message: String,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncItem {
    pub repo_id: i64,
    pub name: String,
    pub outcome: SyncOutcome,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct SyncSummary {
    pub updated: usize,
    pub up_to_date: usize,
    pub needs_you: usize,
    pub errors: usize,
    pub items: Vec<SyncItem>,
}

impl SyncSummary {
    fn from_items(items: Vec<SyncItem>) -> Self {
        let mut s = SyncSummary::default();
        for item in &items {
            match item.outcome {
                SyncOutcome::Updated { .. } => s.updated += 1,
                SyncOutcome::UpToDate => s.up_to_date += 1,
                SyncOutcome::NeedsYou { .. } => s.needs_you += 1,
                SyncOutcome::Error { .. } => s.errors += 1,
            }
        }
        s.items = items;
        s
    }
}

/// Um "Sincronizar todos" por vez.
#[derive(Default)]
pub struct SyncState {
    running: AtomicBool,
}

impl SyncState {
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }
}

/// Busca um repo e, se houver o que trazer e for seguro, faz fast-forward.
fn sync_one(app: &AppHandle, repo: &Repo) -> SyncOutcome {
    let fetched = monitor::refresh(app, repo, true);
    if let Some(message) = fetched.status.error.clone() {
        return SyncOutcome::Error { message };
    }
    if fetched.status.behind == 0 {
        return SyncOutcome::UpToDate;
    }
    let outcome = match pull::fast_forward(&PathBuf::from(&repo.path), &repo.default_branch) {
        Ok(p) if p.commits == 0 => SyncOutcome::UpToDate,
        Ok(p) => SyncOutcome::Updated { commits: p.commits },
        Err(Blocked::Error(message)) => SyncOutcome::Error { message },
        Err(blocked) => SyncOutcome::NeedsYou {
            reason: blocked.to_string(),
        },
    };
    if matches!(outcome, SyncOutcome::Updated { .. }) {
        monitor::refresh(app, repo, false);
    }
    outcome
}

/// "Sincronizar todos": fetch em todos e fast-forward só nos repos limpos na
/// branch padrão. Mostra a notificação com o resumo ao terminar.
#[tauri::command]
pub async fn sync_all(app: AppHandle) -> Result<SyncSummary, String> {
    if app
        .state::<SyncState>()
        .running
        .swap(true, Ordering::SeqCst)
    {
        return Err("a sincronização já está em andamento".into());
    }
    let task_app = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let app = task_app;
        let repos = app
            .state::<Db>()
            .with(store::list_repos)
            .unwrap_or_default();
        let total = repos.len();
        let done = AtomicUsize::new(0);
        let _ = app.emit(
            SYNC_PROGRESS,
            serde_json::json!({ "done": 0, "total": total }),
        );
        let items = monitor::run_pool(&repos, monitor::max_parallel(&app), |repo| {
            let item = SyncItem {
                repo_id: repo.id,
                name: repo.name.clone(),
                outcome: sync_one(&app, repo),
            };
            let n = done.fetch_add(1, Ordering::SeqCst) + 1;
            let _ = app.emit(
                SYNC_PROGRESS,
                serde_json::json!({ "done": n, "total": total }),
            );
            item
        });
        SyncSummary::from_items(items)
    })
    .await
    .map_err(|e| e.to_string());
    app.state::<SyncState>()
        .running
        .store(false, Ordering::SeqCst);

    let summary = result?;
    if let Err(e) = app.emit(SYNC_DONE, &summary) {
        log::error!("falha ao emitir {SYNC_DONE}: {e}");
    }
    window::set_mode(&app, Mode::Notification, false);
    Ok(summary)
}

/// Sincroniza um repo só: fetch e, se for seguro, fast-forward. Usa a mesma
/// trava do "Sincronizar todos", para dois `git` não disputarem o mesmo repo.
#[tauri::command]
pub async fn sync_repo(app: AppHandle, id: i64) -> Result<SyncOutcome, String> {
    let repo = app
        .state::<Db>()
        .with(|c| store::get_repo(c, id))
        .map_err(|e| e.to_string())?;
    if app
        .state::<SyncState>()
        .running
        .swap(true, Ordering::SeqCst)
    {
        return Err("já há uma sincronização em andamento".into());
    }
    let task_app = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || sync_one(&task_app, &repo))
        .await
        .map_err(|e| e.to_string());
    app.state::<SyncState>()
        .running
        .store(false, Ordering::SeqCst);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(outcome: SyncOutcome) -> SyncItem {
        SyncItem {
            repo_id: 1,
            name: "r".into(),
            outcome,
        }
    }

    #[test]
    fn resumo_conta_cada_resultado() {
        let s = SyncSummary::from_items(vec![
            item(SyncOutcome::Updated { commits: 3 }),
            item(SyncOutcome::Updated { commits: 1 }),
            item(SyncOutcome::UpToDate),
            item(SyncOutcome::NeedsYou {
                reason: "alterado".into(),
            }),
            item(SyncOutcome::Error {
                message: "x".into(),
            }),
        ]);
        assert_eq!(
            (s.updated, s.up_to_date, s.needs_you, s.errors),
            (2, 1, 1, 1)
        );
        assert_eq!(s.items.len(), 5);
    }
}

/// Abre no navegador a página do repositório (GitHub, Bitbucket, Azure
/// DevOps...): o link definido pelo usuário ou o derivado do remoto (T27).
#[tauri::command]
pub fn open_repo_page(app: AppHandle, id: i64) -> Result<String, String> {
    let repo = app
        .state::<Db>()
        .with(|c| store::get_repo(c, id))
        .map_err(|e| e.to_string())?;
    let url = repo
        .page()
        .ok_or("o repositório não tem link da página; defina um no cadastro dele")?
        .to_string();
    tauri_plugin_opener::open_url(&url, None::<&str>).map_err(|e| e.to_string())?;
    Ok(url)
}
