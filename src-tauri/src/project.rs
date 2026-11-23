//! Projeto atual (T15): o último repo aberto pela ilha, com o status dele.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::db::store::{self, Repo, StoredStatus};
use crate::db::Db;
use crate::monitor;

/// Evento emitido quando o projeto atual muda (payload: id do repo).
pub const CURRENT_CHANGED: &str = "current-changed";

#[derive(Debug, Clone, Serialize)]
pub struct Project {
    pub repo: Repo,
    pub group: Option<String>,
    pub status: Option<StoredStatus>,
}

/// Monta a visão de um repo com grupo e último status conhecido.
pub fn project(app: &AppHandle, repo: Repo) -> Project {
    let group = repo.group_id.and_then(|gid| {
        app.state::<Db>()
            .with(store::list_groups)
            .ok()?
            .into_iter()
            .find(|g| g.id == gid)
            .map(|g| g.name)
    });
    let status = monitor::status_of(app, repo.id);
    Project {
        repo,
        group,
        status,
    }
}

pub fn current(app: &AppHandle) -> Option<Project> {
    let db = app.state::<Db>();
    let id = db.with(store::current_repo_id).ok()??;
    let repo = db.with(|c| store::get_repo(c, id)).ok()?;
    Some(project(app, repo))
}

/// Registra a troca e avisa a interface que o projeto atual mudou.
pub fn set_current(app: &AppHandle, repo_id: i64) {
    if let Err(e) = app.state::<Db>().with(|c| store::record_switch(c, repo_id)) {
        log::error!("falha ao registrar a troca: {e}");
    }
    if let Err(e) = app.emit(CURRENT_CHANGED, repo_id) {
        log::error!("falha ao emitir {CURRENT_CHANGED}: {e}");
    }
}

#[tauri::command]
pub fn current_project(app: AppHandle) -> Option<Project> {
    current(&app)
}
