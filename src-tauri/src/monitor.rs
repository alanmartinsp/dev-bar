//! Acompanhamento do status dos repos (T14 e T15).
//!
//! - Guarda em memória o último status de cada repo, carregado do banco na
//!   inicialização, para a ilha abrir já com dados.
//! - Roda `git fetch` em todos os repos segundo a agenda cron de `settings`,
//!   com no máximo `fetch.max_parallel` repos ao mesmo tempo.
//! - Grava cada resultado em `repo_status` e emite `repo-status-changed`
//!   só quando o status realmente muda.

use std::collections::HashMap;
use std::path::Path;
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::Duration;

use chrono::{DateTime, Local, Utc};
use croner::Cron;
use tauri::{AppHandle, Emitter, Manager};

use crate::db::store::{self, Repo, StoredStatus};
use crate::db::Db;
use crate::git::{self, status};

/// Evento com o novo `StoredStatus` de um repo.
pub const STATUS_CHANGED: &str = "repo-status-changed";

pub const DEFAULT_CRON: &str = "0 */2 * * *";
const DEFAULT_PARALLEL: usize = 4;
pub const MAX_PARALLEL: usize = 8;

#[derive(Default)]
pub struct Monitor {
    cache: Mutex<HashMap<i64, StoredStatus>>,
    /// Avisa o agendador para reler a expressão cron.
    reschedule: Mutex<Option<Sender<()>>>,
    /// Um "buscar todos" por vez.
    fetching_all: AtomicBool,
}

/// Carrega o último status conhecido e inicia o agendador.
pub fn setup(app: &AppHandle) {
    let saved = app
        .state::<Db>()
        .with(store::load_statuses)
        .unwrap_or_else(|e| {
            log::error!("falha ao carregar o status salvo: {e}");
            Vec::new()
        });
    let monitor = Monitor::default();
    *monitor.cache.lock().unwrap() = saved.into_iter().map(|s| (s.repo_id, s)).collect();

    let (tx, rx) = mpsc::channel();
    *monitor.reschedule.lock().unwrap() = Some(tx);
    app.manage(monitor);

    let app = app.clone();
    std::thread::spawn(move || {
        // Um ciclo completo ao iniciar, depois segue a agenda.
        fetch_all(&app);
        loop {
            let wait = next_wait(&cron_expr(&app));
            match rx.recv_timeout(wait) {
                Ok(()) => continue,
                Err(RecvTimeoutError::Timeout) => {
                    fetch_all(&app);
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    });
}

/// Relê a agenda (chamado quando `fetch.cron` muda nas configurações).
pub fn reschedule(app: &AppHandle) {
    if let Some(tx) = app.state::<Monitor>().reschedule.lock().unwrap().as_ref() {
        let _ = tx.send(());
    }
}

fn setting(app: &AppHandle, key: &str) -> Option<String> {
    app.state::<Db>()
        .with(|c| store::get_setting(c, key))
        .ok()
        .flatten()
}

fn cron_expr(app: &AppHandle) -> String {
    setting(app, "fetch.cron").unwrap_or_else(|| DEFAULT_CRON.into())
}

fn max_parallel(app: &AppHandle) -> usize {
    setting(app, "fetch.max_parallel")
        .and_then(|v| v.parse().ok())
        .unwrap_or(DEFAULT_PARALLEL)
        .clamp(1, MAX_PARALLEL)
}

/// Próximas `n` execuções da expressão cron, para validar e mostrar prévia.
pub fn next_runs(expr: &str, n: usize) -> Result<Vec<DateTime<Local>>, String> {
    let cron = Cron::from_str(expr.trim()).map_err(|e| format!("expressão cron inválida: {e}"))?;
    let runs: Vec<_> = cron.iter_after(Local::now()).take(n).collect();
    if runs.is_empty() {
        return Err("a expressão cron nunca executa".into());
    }
    Ok(runs)
}

/// Tempo até a próxima execução. Expressão inválida cai no padrão de 2 horas.
fn next_wait(expr: &str) -> Duration {
    match next_runs(expr, 1) {
        Ok(runs) => (runs[0] - Local::now()).to_std().unwrap_or(Duration::ZERO),
        Err(e) => {
            log::error!("{e}; usando o intervalo padrão de 2 horas");
            Duration::from_secs(2 * 60 * 60)
        }
    }
}

/// Status em memória de todos os repos.
pub fn statuses(app: &AppHandle) -> Vec<StoredStatus> {
    app.state::<Monitor>()
        .cache
        .lock()
        .unwrap()
        .values()
        .cloned()
        .collect()
}

pub fn status_of(app: &AppHandle, repo_id: i64) -> Option<StoredStatus> {
    app.state::<Monitor>()
        .cache
        .lock()
        .unwrap()
        .get(&repo_id)
        .cloned()
}

/// Recalcula o status de um repo, com ou sem `git fetch` antes. Bloqueante.
pub fn refresh(app: &AppHandle, repo: &Repo, fetch: bool) -> StoredStatus {
    let dir = Path::new(&repo.path);
    let mut fetch_error = None;
    let fetched_at = if fetch {
        if let Err(e) = git::run(dir, &["fetch", "--quiet", "origin"]) {
            fetch_error = Some(format!("fetch falhou: {e}"));
        }
        Some(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
    } else {
        None
    };

    let mut computed = status::compute(dir, &repo.default_branch);
    if computed.error.is_none() {
        computed.error = fetch_error;
    }
    store_status(app, repo.id, computed, fetched_at)
}

/// Grava, atualiza o cache e emite o evento se o status mudou.
fn store_status(
    app: &AppHandle,
    repo_id: i64,
    status: status::RepoStatus,
    fetched_at: Option<String>,
) -> StoredStatus {
    if let Err(e) = app
        .state::<Db>()
        .with(|c| store::save_status(c, repo_id, &status, fetched_at.as_deref()))
    {
        log::error!("falha ao gravar o status do repo {repo_id}: {e}");
    }
    let monitor = app.state::<Monitor>();
    let mut cache = monitor.cache.lock().unwrap();
    let previous = cache.get(&repo_id).cloned();
    let entry = StoredStatus {
        repo_id,
        fetched_at: fetched_at.or_else(|| previous.as_ref().and_then(|p| p.fetched_at.clone())),
        status,
    };
    cache.insert(repo_id, entry.clone());
    drop(cache);

    let changed = previous.as_ref().map(|p| &p.status) != Some(&entry.status)
        || previous.as_ref().map(|p| &p.fetched_at) != Some(&entry.fetched_at);
    if changed {
        if let Err(e) = app.emit(STATUS_CHANGED, &entry) {
            log::error!("falha ao emitir {STATUS_CHANGED}: {e}");
        }
    }
    entry
}

/// Remove do cache um repo que saiu do cadastro.
pub fn forget(app: &AppHandle, repo_id: i64) {
    app.state::<Monitor>()
        .cache
        .lock()
        .unwrap()
        .remove(&repo_id);
}

/// Busca todos os repos cadastrados. Devolve `None` se já havia uma busca
/// geral em andamento, ou os status resultantes.
pub fn fetch_all(app: &AppHandle) -> Option<Vec<StoredStatus>> {
    let monitor = app.state::<Monitor>();
    if monitor.fetching_all.swap(true, Ordering::SeqCst) {
        return None;
    }
    let repos = app
        .state::<Db>()
        .with(store::list_repos)
        .unwrap_or_default();
    let results = run_pool(&repos, max_parallel(app), |repo| refresh(app, repo, true));
    monitor.fetching_all.store(false, Ordering::SeqCst);
    Some(results)
}

/// Aplica `f` a todos os itens com no máximo `workers` execuções simultâneas,
/// mantendo a ordem dos resultados.
pub fn run_pool<T: Sync, R: Send>(
    items: &[T],
    workers: usize,
    f: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let results: Vec<Mutex<Option<R>>> = items.iter().map(|_| Mutex::new(None)).collect();
    std::thread::scope(|scope| {
        for _ in 0..workers.clamp(1, items.len().max(1)) {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                let Some(item) = items.get(i) else { break };
                *results[i].lock().unwrap() = Some(f(item));
            });
        }
    });
    results
        .into_iter()
        .map(|r| r.into_inner().unwrap().expect("todo item é processado"))
        .collect()
}

#[tauri::command]
pub fn list_statuses(app: AppHandle) -> Vec<StoredStatus> {
    statuses(&app)
}

/// Recalcula o status de um repo; com `fetch`, busca o remoto antes.
#[tauri::command]
pub async fn refresh_repo(app: AppHandle, id: i64, fetch: bool) -> Result<StoredStatus, String> {
    let repo = app
        .state::<Db>()
        .with(|c| store::get_repo(c, id))
        .map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || refresh(&app, &repo, fetch))
        .await
        .map_err(|e| e.to_string())
}

/// Próximas execuções de uma expressão cron (prévia nas configurações).
#[tauri::command]
pub fn preview_cron(expr: String) -> Result<Vec<String>, String> {
    Ok(next_runs(&expr, 3)?
        .into_iter()
        .map(|t| t.format("%d/%m %H:%M").to_string())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn pool_respeita_o_limite_de_paralelismo() {
        let running = AtomicUsize::new(0);
        let peak = AtomicUsize::new(0);
        let items: Vec<u32> = (0..32).collect();
        let out = run_pool(&items, 4, |n| {
            let now = running.fetch_add(1, Ordering::SeqCst) + 1;
            peak.fetch_max(now, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(5));
            running.fetch_sub(1, Ordering::SeqCst);
            n * 2
        });
        assert_eq!(out, items.iter().map(|n| n * 2).collect::<Vec<_>>());
        assert!(peak.load(Ordering::SeqCst) <= 4);
        assert!(peak.load(Ordering::SeqCst) > 1, "deveria rodar em paralelo");
    }

    #[test]
    fn pool_vazio() {
        let out: Vec<u32> = run_pool(&[] as &[u32], 4, |n| *n);
        assert!(out.is_empty());
    }

    #[test]
    fn cron_padrao_roda_a_cada_2_horas() {
        let runs = next_runs(DEFAULT_CRON, 3).unwrap();
        assert_eq!((runs[1] - runs[0]).num_hours(), 2);
        assert_eq!((runs[2] - runs[1]).num_hours(), 2);
    }

    #[test]
    fn cron_invalido_da_erro() {
        assert!(next_runs("toda hora", 1).is_err());
        assert!(next_runs("99 * * * *", 1).is_err());
    }

    #[test]
    fn espera_ate_a_proxima_execucao() {
        let wait = next_wait("* * * * *");
        assert!(wait <= Duration::from_secs(60));
        let fallback = next_wait("invalida");
        assert_eq!(fallback, Duration::from_secs(7200));
    }
}
