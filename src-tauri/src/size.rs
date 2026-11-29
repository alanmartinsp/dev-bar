//! Tamanho da pasta de um repo no disco.
//!
//! Só é calculado quando a página do repo abre, numa thread de fundo, e fica
//! em memória por alguns minutos. Abrir outro repo cancela a conta anterior.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::db::{store, Db};

/// Por quanto tempo um tamanho calculado é reaproveitado.
const TTL: Duration = Duration::from_secs(10 * 60);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct RepoSize {
    /// Pasta inteira, em bytes (inclui dependências e arquivos ignorados).
    pub total: u64,
    /// Só a pasta `.git` (o histórico).
    pub git: u64,
}

#[derive(Default)]
pub struct SizeState {
    cache: Mutex<HashMap<String, (Instant, RepoSize)>>,
    /// Pedido mais recente; as contas de pedidos anteriores param.
    latest: AtomicU64,
}

/// Soma os arquivos da pasta. Não segue links nem junções, para não contar
/// fora da pasta nem entrar em laço. `None` se `cancelled` virar verdadeiro.
fn measure(root: &Path, cancelled: impl Fn() -> bool) -> Option<RepoSize> {
    let git_dir = root.join(".git");
    let mut size = RepoSize::default();
    let mut pending = vec![(root.to_path_buf(), false)];
    while let Some((dir, in_git)) = pending.pop() {
        if cancelled() {
            return None;
        }
        // Pastas sem permissão ou apagadas no meio da conta são ignoradas.
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                let path = entry.path();
                let in_git = in_git || path == git_dir;
                pending.push((path, in_git));
            } else if let Ok(meta) = entry.metadata() {
                size.total += meta.len();
                if in_git {
                    size.git += meta.len();
                }
            }
        }
    }
    Some(size)
}

/// Tamanho do repo. `None` quando a conta foi cancelada por outro pedido.
#[tauri::command]
pub async fn repo_size(app: AppHandle, id: i64) -> Result<Option<RepoSize>, String> {
    let repo = app
        .state::<Db>()
        .with(|c| store::get_repo(c, id))
        .map_err(|e| e.to_string())?;
    let ticket = app
        .state::<SizeState>()
        .latest
        .fetch_add(1, Ordering::SeqCst)
        + 1;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<SizeState>();
        let cached = state.cache.lock().unwrap().get(&repo.path).copied();
        if let Some((_, size)) = cached.filter(|(at, _)| at.elapsed() < TTL) {
            return Ok(Some(size));
        }
        let root = Path::new(&repo.path);
        if !root.is_dir() {
            return Err("a pasta não existe mais".into());
        }
        let size = measure(root, || state.latest.load(Ordering::SeqCst) != ticket);
        if let Some(size) = size {
            state
                .cache
                .lock()
                .unwrap()
                .insert(repo.path, (Instant::now(), size));
        }
        Ok(size)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn soma_a_pasta_e_separa_o_git() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join(".git/objects")).unwrap();
        fs::create_dir_all(dir.path().join("src/.git")).unwrap();
        fs::write(dir.path().join(".git/objects/a"), [0; 100]).unwrap();
        fs::write(dir.path().join("src/main.rs"), [0; 30]).unwrap();
        // Um `.git` aninhado não é o histórico deste repo.
        fs::write(dir.path().join("src/.git/x"), [0; 5]).unwrap();
        assert_eq!(
            measure(dir.path(), || false),
            Some(RepoSize {
                total: 135,
                git: 100
            })
        );
    }

    #[test]
    fn cancelar_para_a_conta() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(measure(dir.path(), || true), None);
    }

    /// Mede pastas reais (separadas por `;`):
    /// `DEV_BAR_TEST_REPO=<pastas> cargo test --release -- --ignored mede_tamanho_real --nocapture`
    #[test]
    #[ignore]
    fn mede_tamanho_real() {
        let paths = std::env::var("DEV_BAR_TEST_REPO").expect("defina DEV_BAR_TEST_REPO");
        for path in paths.split(';') {
            let start = Instant::now();
            let size = measure(Path::new(path), || false).unwrap();
            println!(
                "{path}: {} MB (.git {} MB) em {:?}",
                size.total >> 20,
                size.git >> 20,
                start.elapsed()
            );
        }
    }
}
