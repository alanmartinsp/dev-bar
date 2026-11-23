//! Projetos: repos cadastrados com grupo e último status (T15, T19).
//!
//! O projeto atual é o último repo aberto pela ilha.

use std::collections::HashMap;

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

/// Todos os projetos, já com grupo e status (uma leitura de cada tabela).
pub fn all(app: &AppHandle) -> Vec<Project> {
    let db = app.state::<Db>();
    let repos = db.with(store::list_repos).unwrap_or_default();
    let groups: HashMap<i64, String> = db
        .with(store::list_groups)
        .unwrap_or_default()
        .into_iter()
        .map(|g| (g.id, g.name))
        .collect();
    let statuses: HashMap<i64, StoredStatus> = monitor::statuses(app)
        .into_iter()
        .map(|s| (s.repo_id, s))
        .collect();
    repos
        .into_iter()
        .map(|repo| Project {
            group: repo.group_id.and_then(|g| groups.get(&g).cloned()),
            status: statuses.get(&repo.id).cloned(),
            repo,
        })
        .collect()
}

pub fn by_id(app: &AppHandle, id: i64) -> Option<Project> {
    all(app).into_iter().find(|p| p.repo.id == id)
}

pub fn current(app: &AppHandle) -> Option<Project> {
    let id = app.state::<Db>().with(store::current_repo_id).ok()??;
    by_id(app, id)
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

/// Dados do trocador: todos os projetos e o id do atual.
#[derive(Debug, Serialize)]
pub struct SwitcherData {
    pub current_id: Option<i64>,
    pub projects: Vec<Project>,
}

/// Lido da memória do núcleo e do SQLite local: o trocador abre sem esperar git.
#[tauri::command]
pub fn switcher_data(app: AppHandle) -> SwitcherData {
    SwitcherData {
        current_id: app
            .state::<Db>()
            .with(store::current_repo_id)
            .ok()
            .flatten(),
        projects: all(&app),
    }
}
