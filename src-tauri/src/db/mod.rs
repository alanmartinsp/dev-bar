//! Cadastro e dados: SQLite local (`%APPDATA%\dev-bar\dev-bar.db`) via `rusqlite`.
//!
//! O esquema evolui por migrações versionadas, aplicadas na inicialização. A
//! versão atual do banco fica em `PRAGMA user_version`.

pub mod commands;
mod migrations;
pub mod store;

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::Connection;
use tauri::{AppHandle, Manager};

/// Pasta do app dentro de `%APPDATA%`.
const APP_DIR: &str = "dev-bar";
const FILE_NAME: &str = "dev-bar.db";

/// Conexão compartilhada com o banco, gerenciada pelo Tauri.
pub struct Db(pub Mutex<Connection>);

impl Db {
    /// Executa `f` com a conexão, segurando o lock só durante a chamada.
    pub fn with<T>(&self, f: impl FnOnce(&Connection) -> T) -> T {
        let conn = self.0.lock().unwrap_or_else(|e| e.into_inner());
        f(&conn)
    }

    /// Como `with`, para operações que precisam de transação.
    pub fn with_mut<T>(&self, f: impl FnOnce(&mut Connection) -> T) -> T {
        let mut conn = self.0.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut conn)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("erro no banco de dados: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("não foi possível criar a pasta do banco {path}: {source}")]
    Dir {
        path: String,
        source: std::io::Error,
    },
    #[error("não foi possível localizar %APPDATA%: {0}")]
    AppData(String),
}

/// Caminho padrão do banco: `%APPDATA%\dev-bar\dev-bar.db`.
pub fn default_path(app: &AppHandle) -> Result<PathBuf, Error> {
    let roaming = app
        .path()
        .data_dir()
        .map_err(|e| Error::AppData(e.to_string()))?;
    Ok(roaming.join(APP_DIR).join(FILE_NAME))
}

/// Abre o banco no caminho padrão, aplica as migrações e o registra no Tauri.
pub fn setup(app: &AppHandle) -> Result<(), Error> {
    let path = default_path(app)?;
    let conn = open(&path)?;
    app.manage(Db(Mutex::new(conn)));
    Ok(())
}

/// Abre (ou cria) o banco em `path` e aplica as migrações pendentes.
pub fn open(path: &Path) -> Result<Connection, Error> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|source| Error::Dir {
            path: dir.display().to_string(),
            source,
        })?;
    }
    let mut conn = Connection::open(path)?;
    configure(&conn)?;
    migrations::apply(&mut conn)?;
    Ok(conn)
}

/// Ajustes por conexão: chaves estrangeiras ativas e WAL para leituras sem
/// bloquear a escrita do fetch em segundo plano.
fn configure(conn: &Connection) -> rusqlite::Result<()> {
    conn.pragma_update(None, "foreign_keys", true)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_db() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join(FILE_NAME);
        (dir, path)
    }

    fn tables(conn: &Connection) -> Vec<String> {
        let mut stmt = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name")
            .unwrap();
        stmt.query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    fn columns(conn: &Connection, table: &str) -> Vec<String> {
        let mut stmt = conn
            .prepare(&format!("SELECT name FROM pragma_table_info('{table}')"))
            .unwrap();
        stmt.query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    #[test]
    fn cria_o_banco_com_todas_as_tabelas() {
        let (_dir, path) = temp_db();
        let conn = open(&path).unwrap();
        assert!(path.exists());
        assert_eq!(
            tables(&conn),
            [
                "groups",
                "recent_switches",
                "repo_commands",
                "repo_status",
                "repos",
                "settings"
            ]
        );
        assert_eq!(
            columns(&conn, "repos"),
            [
                "id",
                "name",
                "path",
                "remote_url",
                "group_id",
                "default_branch",
                "pinned",
                "created_at",
                "page_url"
            ]
        );
        assert_eq!(
            columns(&conn, "repo_status"),
            [
                "repo_id",
                "branch",
                "behind",
                "dirty_files",
                "state",
                "last_commit_sha",
                "last_commit_msg",
                "last_commit_at",
                "fetched_at",
                "error"
            ]
        );
    }

    #[test]
    fn popula_as_configuracoes_padrao() {
        let (_dir, path) = temp_db();
        let conn = open(&path).unwrap();
        let get = |key: &str| -> String {
            conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
                r.get(0)
            })
            .unwrap()
        };
        assert_eq!(get("shortcut.open_switcher"), "Ctrl+Alt+J");
        assert_eq!(get("fetch.cron"), "0 */2 * * *");
        assert_eq!(get("fetch.max_parallel"), "4");
        assert_eq!(get("terminal.default"), "windows-terminal");
        assert_eq!(get("editor.default"), "vscode");
    }

    #[test]
    fn reabrir_nao_reaplica_migracoes_nem_apaga_dados() {
        let (_dir, path) = temp_db();
        {
            let conn = open(&path).unwrap();
            conn.execute(
                "INSERT INTO repos (name, path, default_branch) VALUES ('crm-api', 'C:/repos/crm-api', 'main')",
                [],
            )
            .unwrap();
            conn.execute(
                "UPDATE settings SET value = '0 * * * *' WHERE key = 'fetch.cron'",
                [],
            )
            .unwrap();
        }
        let conn = open(&path).unwrap();
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, migrations::latest_version());
        let repos: i64 = conn
            .query_row("SELECT COUNT(*) FROM repos", [], |r| r.get(0))
            .unwrap();
        assert_eq!(repos, 1);
        let cron: String = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'fetch.cron'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(cron, "0 * * * *", "valor do usuário não é sobrescrito");
    }

    #[test]
    fn caminho_do_repo_e_unico() {
        let (_dir, path) = temp_db();
        let conn = open(&path).unwrap();
        let insert =
            "INSERT INTO repos (name, path, default_branch) VALUES ('a', 'C:/repos/a', 'main')";
        conn.execute(insert, []).unwrap();
        assert!(conn.execute(insert, []).is_err());
    }

    #[test]
    fn remover_grupo_deixa_repos_sem_grupo() {
        let (_dir, path) = temp_db();
        let conn = open(&path).unwrap();
        conn.execute("INSERT INTO groups (name) VALUES ('CRM')", [])
            .unwrap();
        conn.execute(
            "INSERT INTO repos (name, path, group_id, default_branch) VALUES ('crm-api', 'C:/r/crm-api', 1, 'main')",
            [],
        )
        .unwrap();
        conn.execute("DELETE FROM groups WHERE id = 1", []).unwrap();
        let group: Option<i64> = conn
            .query_row("SELECT group_id FROM repos", [], |r| r.get(0))
            .unwrap();
        assert_eq!(group, None);
    }

    #[test]
    fn remover_repo_apaga_status_comandos_e_recentes() {
        let (_dir, path) = temp_db();
        let conn = open(&path).unwrap();
        conn.execute_batch(
            "INSERT INTO repos (name, path, default_branch) VALUES ('crm-api', 'C:/r/crm-api', 'main');
             INSERT INTO repo_status (repo_id, state) VALUES (1, 'em_dia');
             INSERT INTO repo_commands (repo_id, command) VALUES (1, 'docker compose up -d');
             INSERT INTO recent_switches (repo_id) VALUES (1);
             DELETE FROM repos WHERE id = 1;",
        )
        .unwrap();
        for table in ["repo_status", "repo_commands", "recent_switches"] {
            let n: i64 = conn
                .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
                .unwrap();
            assert_eq!(n, 0, "{table} deveria estar vazia");
        }
    }

    #[test]
    fn estado_do_status_so_aceita_os_cinco_valores() {
        let (_dir, path) = temp_db();
        let conn = open(&path).unwrap();
        conn.execute(
            "INSERT INTO repos (name, path, default_branch) VALUES ('a', 'C:/r/a', 'main')",
            [],
        )
        .unwrap();
        for state in ["em_dia", "atras", "alterado", "rebase", "conflito"] {
            conn.execute(
                "INSERT OR REPLACE INTO repo_status (repo_id, state) VALUES (1, ?1)",
                [state],
            )
            .unwrap();
        }
        assert!(conn
            .execute(
                "INSERT OR REPLACE INTO repo_status (repo_id, state) VALUES (1, 'outro')",
                []
            )
            .is_err());
    }
}
