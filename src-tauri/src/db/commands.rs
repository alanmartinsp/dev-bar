//! Comandos IPC do cadastro. Cada alteração emite `repos-changed`.

use std::collections::BTreeMap;

use rusqlite::Connection;
use tauri::{AppHandle, Emitter, State};

use super::store::{self, Group, Repo, RepoInput};
use super::Db;
use crate::{monitor, window};

/// Evento emitido depois de qualquer alteração no cadastro de repos ou grupos.
pub const REPOS_CHANGED: &str = "repos-changed";

/// Evento emitido depois de alterar configurações.
pub const SETTINGS_CHANGED: &str = "settings-changed";

fn with_db<T>(
    db: &State<'_, Db>,
    f: impl FnOnce(&Connection) -> store::Result<T>,
) -> Result<T, String> {
    db.with(f).map_err(|e| e.to_string())
}

/// Recalcula o status de um repo em segundo plano (com fetch), sem segurar o comando.
fn refresh_in_background(app: &AppHandle, repo: &Repo) {
    let (app, repo) = (app.clone(), repo.clone());
    std::thread::spawn(move || {
        monitor::refresh(&app, &repo, true);
    });
}

fn changed(app: &AppHandle) {
    if let Err(e) = app.emit(REPOS_CHANGED, ()) {
        log::error!("falha ao emitir {REPOS_CHANGED}: {e}");
    }
}

#[tauri::command]
pub fn list_repos(db: State<'_, Db>) -> Result<Vec<Repo>, String> {
    let mut repos = with_db(&db, store::list_repos)?;
    for repo in &mut repos {
        repo.missing = !std::path::Path::new(&repo.path).is_dir();
    }
    Ok(repos)
}

#[tauri::command]
pub fn create_repo(app: AppHandle, db: State<'_, Db>, input: RepoInput) -> Result<Repo, String> {
    let repo = with_db(&db, |c| store::create_repo(c, &input))?;
    changed(&app);
    refresh_in_background(&app, &repo);
    Ok(repo)
}

#[tauri::command]
pub fn update_repo(
    app: AppHandle,
    db: State<'_, Db>,
    id: i64,
    input: RepoInput,
) -> Result<Repo, String> {
    let repo = with_db(&db, |c| store::update_repo(c, id, &input))?;
    changed(&app);
    refresh_in_background(&app, &repo);
    Ok(repo)
}

#[tauri::command]
pub fn set_pinned(app: AppHandle, db: State<'_, Db>, id: i64, pinned: bool) -> Result<(), String> {
    with_db(&db, |c| store::set_pinned(c, id, pinned))?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub fn delete_repo(app: AppHandle, db: State<'_, Db>, id: i64) -> Result<(), String> {
    with_db(&db, |c| store::delete_repo(c, id))?;
    monitor::forget(&app, id);
    changed(&app);
    Ok(())
}

/// Comandos rodados no terminal ao trocar para o repo (T33).
#[tauri::command]
pub fn get_repo_commands(db: State<'_, Db>, id: i64) -> Result<Vec<String>, String> {
    with_db(&db, |c| store::repo_commands(c, id))
}

#[tauri::command]
pub fn set_repo_commands(db: State<'_, Db>, id: i64, commands: Vec<String>) -> Result<(), String> {
    db.with_mut(|c| store::set_repo_commands(c, id, &commands))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_groups(db: State<'_, Db>) -> Result<Vec<Group>, String> {
    with_db(&db, store::list_groups)
}

#[tauri::command]
pub fn create_group(app: AppHandle, db: State<'_, Db>, name: String) -> Result<Group, String> {
    let group = with_db(&db, |c| store::create_group(c, &name))?;
    changed(&app);
    Ok(group)
}

#[tauri::command]
pub fn rename_group(
    app: AppHandle,
    db: State<'_, Db>,
    id: i64,
    name: String,
) -> Result<(), String> {
    with_db(&db, |c| store::rename_group(c, id, &name))?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub fn delete_group(app: AppHandle, db: State<'_, Db>, id: i64) -> Result<(), String> {
    with_db(&db, |c| store::delete_group(c, id))?;
    changed(&app);
    Ok(())
}

#[tauri::command]
pub fn get_settings(db: State<'_, Db>) -> Result<BTreeMap<String, String>, String> {
    with_db(&db, store::all_settings)
}

#[tauri::command]
pub fn set_setting(
    app: AppHandle,
    db: State<'_, Db>,
    key: String,
    value: String,
) -> Result<(), String> {
    validate_setting(&key, &value)?;
    with_db(&db, |c| store::set_setting(c, &key, &value))?;
    // Trocar a borda nas configurações volta a barra para o centro dela: o
    // ponto antigo (de um arraste) deixaria a barra num lugar difícil de achar.
    if key == window::POSITION_KEY {
        with_db(&db, |c| store::set_setting(c, window::OFFSET_KEY, "0.5"))?;
        let _ = app.emit(SETTINGS_CHANGED, window::OFFSET_KEY);
    }
    if key.starts_with("fetch.") {
        monitor::reschedule(&app);
    }
    if key == window::POSITION_KEY || key == window::OFFSET_KEY {
        window::reposition(&app);
    }
    if key == window::HOVER_DELAY_KEY {
        window::apply_hover_delay(&app);
    }
    if key == window::PILL_HIDDEN_KEY {
        window::apply_pill_hidden(&app, value == "true");
    }
    if let Err(e) = app.emit(SETTINGS_CHANGED, &key) {
        log::error!("falha ao emitir {SETTINGS_CHANGED}: {e}");
    }
    Ok(())
}

/// Recusa valores inválidos antes de gravar (o agendador depende deles).
fn validate_setting(key: &str, value: &str) -> Result<(), String> {
    match key {
        "fetch.cron" => monitor::next_runs(value, 1).map(|_| ()),
        "fetch.max_parallel" => match value.trim().parse::<usize>() {
            Ok(n) if (1..=monitor::MAX_PARALLEL).contains(&n) => Ok(()),
            _ => Err(format!(
                "o paralelismo deve ser um número de 1 a {}",
                monitor::MAX_PARALLEL
            )),
        },
        k if k.starts_with("editor.") || k == crate::apps::TERMINAL_KEY => {
            crate::apps::validate(k, value)
        }
        k if k == window::POSITION_KEY && window::Anchor::parse(value).is_none() => {
            Err("a borda da barra deve ser top, right, bottom ou left".into())
        }
        k if k == window::OFFSET_KEY && window::parse_offset(value).is_none() => {
            Err("o ponto da borda deve ser um número de 0 a 1".into())
        }
        k if k == window::HOVER_DELAY_KEY && window::parse_hover_delay(value).is_none() => Err(
            format!("o atraso deve ser de 0 a {} ms", window::MAX_HOVER_DELAY_MS),
        ),
        k if k == window::PILL_HIDDEN_KEY && value != "true" && value != "false" => {
            Err("pill.hidden deve ser true ou false".into())
        }
        crate::updates::AUTO_KEY if value != "true" && value != "false" => {
            Err("update.auto deve ser true ou false".into())
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::validate_setting;

    #[test]
    fn valida_configuracoes_do_fetch() {
        assert!(validate_setting("fetch.cron", "0 */2 * * *").is_ok());
        assert!(validate_setting("fetch.cron", "a cada 2 horas").is_err());
        assert!(validate_setting("fetch.max_parallel", "4").is_ok());
        assert!(validate_setting("fetch.max_parallel", "0").is_err());
        assert!(validate_setting("fetch.max_parallel", "9").is_err());
        assert!(validate_setting("terminal.default", "windows-terminal").is_ok());
        assert!(validate_setting("terminal.default", "git-bash").is_ok());
        assert!(validate_setting("terminal.default", "xterm").is_err());
        assert!(validate_setting("editor.default", "vscode-insiders").is_ok());
        assert!(validate_setting("island.position", "right").is_ok());
        assert!(validate_setting("island.position", "left").is_ok());
        assert!(validate_setting("island.position", "center").is_err());
        assert!(validate_setting("island.offset", "0.8").is_ok());
        assert!(validate_setting("island.offset", "2").is_err());
        assert!(validate_setting("island.hover_delay", "300").is_ok());
        assert!(validate_setting("island.hover_delay", "-1").is_err());
        assert!(validate_setting("update.auto", "false").is_ok());
        assert!(validate_setting("update.auto", "talvez").is_err());
    }
}
