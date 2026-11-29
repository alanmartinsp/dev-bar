//! Migrações versionadas do banco.
//!
//! Cada item de `MIGRATIONS` leva o banco da versão `i` para `i + 1`. Para
//! mudar o esquema, acrescente uma migração no fim; nunca edite uma que já
//! foi publicada.

use rusqlite::Connection;

const MIGRATIONS: &[&str] = &[
    // 1: esquema inicial do PRD.
    r#"
    CREATE TABLE groups (
        id         INTEGER PRIMARY KEY,
        name       TEXT    NOT NULL,
        sort_order INTEGER NOT NULL DEFAULT 0
    );

    CREATE TABLE repos (
        id             INTEGER PRIMARY KEY,
        name           TEXT    NOT NULL,
        path           TEXT    NOT NULL UNIQUE,
        remote_url     TEXT,
        group_id       INTEGER REFERENCES groups (id) ON DELETE SET NULL,
        default_branch TEXT    NOT NULL,
        pinned         INTEGER NOT NULL DEFAULT 0 CHECK (pinned IN (0, 1)),
        created_at     TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
    );

    CREATE TABLE repo_commands (
        id         INTEGER PRIMARY KEY,
        repo_id    INTEGER NOT NULL REFERENCES repos (id) ON DELETE CASCADE,
        command    TEXT    NOT NULL,
        sort_order INTEGER NOT NULL DEFAULT 0
    );

    CREATE TABLE repo_status (
        repo_id         INTEGER PRIMARY KEY REFERENCES repos (id) ON DELETE CASCADE,
        branch          TEXT,
        behind          INTEGER NOT NULL DEFAULT 0,
        dirty_files     INTEGER NOT NULL DEFAULT 0,
        state           TEXT    NOT NULL
                        CHECK (state IN ('em_dia', 'atras', 'alterado', 'rebase', 'conflito')),
        last_commit_sha TEXT,
        last_commit_msg TEXT,
        last_commit_at  TEXT,
        fetched_at      TEXT,
        error           TEXT
    );

    CREATE TABLE recent_switches (
        id          INTEGER PRIMARY KEY,
        repo_id     INTEGER NOT NULL REFERENCES repos (id) ON DELETE CASCADE,
        switched_at TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
    );
    CREATE INDEX recent_switches_by_time ON recent_switches (switched_at DESC);

    CREATE TABLE settings (
        key   TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );

    INSERT INTO settings (key, value) VALUES
        ('shortcut.open_switcher', 'Ctrl+Alt+J'),
        ('shortcut.toggle_pill',   'Ctrl+Alt+H'),
        ('fetch.cron',             '0 */2 * * *'),
        ('fetch.max_parallel',     '4'),
        ('terminal.default',       'windows-terminal');
    "#,
    // 2: posição da ilha (topo ou borda direita).
    r#"
    INSERT OR IGNORE INTO settings (key, value) VALUES ('island.position', 'top');
    "#,
    // 3: editor que abre os projetos (o terminal já tinha `terminal.default`).
    r#"
    INSERT OR IGNORE INTO settings (key, value) VALUES ('editor.default', 'vscode');
    "#,
    // 4: ponto da borda da ilha e atraso para mostrar a pílula.
    r#"
    INSERT OR IGNORE INTO settings (key, value) VALUES
        ('island.offset',      '0.5'),
        ('island.hover_delay', '300');
    "#,
    // 5: atalho para mostrar a pílula sem o mouse.
    r#"
    INSERT OR IGNORE INTO settings (key, value) VALUES ('shortcut.show_pill', 'Ctrl+Alt+K');
    "#,
    // 6: link da página do repo, quando não é o derivado do remoto.
    r#"
    ALTER TABLE repos ADD COLUMN page_url TEXT;
    "#,
];

#[cfg(test)]
/// Versão do esquema depois de todas as migrações.
pub fn latest_version() -> i64 {
    MIGRATIONS.len() as i64
}

/// Aplica, em ordem e cada uma numa transação, as migrações ainda não aplicadas.
pub fn apply(conn: &mut Connection) -> rusqlite::Result<()> {
    let current: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for (index, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
        let version = index as i64 + 1;
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", version)?;
        tx.commit()?;
    }
    Ok(())
}
