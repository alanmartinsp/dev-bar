//! Operações de cadastro sobre o banco: repos, grupos e configurações.

use std::collections::BTreeMap;

use rusqlite::{params, Connection, ErrorCode, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("este repositório já está cadastrado: {0}")]
    DuplicatePath(String),
    #[error("{0} não encontrado")]
    NotFound(&'static str),
    #[error("dados inválidos: {0}")]
    Invalid(String),
    #[error("erro no banco de dados: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

pub type Result<T> = std::result::Result<T, StoreError>;

/// Repositório cadastrado.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Repo {
    pub id: i64,
    pub name: String,
    pub path: String,
    pub remote_url: Option<String>,
    pub group_id: Option<i64>,
    pub default_branch: String,
    pub pinned: bool,
    pub created_at: String,
    /// A pasta deixou de existir no disco (calculado na leitura, não gravado).
    pub missing: bool,
}

/// Dados editáveis de um repositório (cadastro e edição).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct RepoInput {
    pub name: String,
    pub path: String,
    pub remote_url: Option<String>,
    pub group_id: Option<i64>,
    pub default_branch: String,
    pub pinned: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Group {
    pub id: i64,
    pub name: String,
    pub sort_order: i64,
}

const REPO_COLUMNS: &str =
    "id, name, path, remote_url, group_id, default_branch, pinned, created_at";

fn repo_from_row(row: &Row<'_>) -> rusqlite::Result<Repo> {
    Ok(Repo {
        id: row.get(0)?,
        name: row.get(1)?,
        path: row.get(2)?,
        remote_url: row.get(3)?,
        group_id: row.get(4)?,
        default_branch: row.get(5)?,
        pinned: row.get(6)?,
        created_at: row.get(7)?,
        missing: false,
    })
}

fn validate(input: &RepoInput) -> Result<()> {
    if input.name.trim().is_empty() {
        return Err(StoreError::Invalid("o nome não pode ficar vazio".into()));
    }
    if input.path.trim().is_empty() {
        return Err(StoreError::Invalid("a pasta não pode ficar vazia".into()));
    }
    if input.default_branch.trim().is_empty() {
        return Err(StoreError::Invalid(
            "a branch padrão não pode ficar vazia".into(),
        ));
    }
    Ok(())
}

/// Traduz a violação de `UNIQUE(path)` para um erro de domínio.
fn map_unique(err: rusqlite::Error, path: &str) -> StoreError {
    match &err {
        rusqlite::Error::SqliteFailure(e, _) if e.code == ErrorCode::ConstraintViolation => {
            StoreError::DuplicatePath(path.to_string())
        }
        _ => StoreError::Sqlite(err),
    }
}

pub fn list_repos(conn: &Connection) -> Result<Vec<Repo>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {REPO_COLUMNS} FROM repos ORDER BY name COLLATE NOCASE"
    ))?;
    let repos = stmt
        .query_map([], repo_from_row)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(repos)
}

pub fn get_repo(conn: &Connection, id: i64) -> Result<Repo> {
    conn.query_row(
        &format!("SELECT {REPO_COLUMNS} FROM repos WHERE id = ?1"),
        [id],
        repo_from_row,
    )
    .optional()?
    .ok_or(StoreError::NotFound("repositório"))
}

pub fn create_repo(conn: &Connection, input: &RepoInput) -> Result<Repo> {
    validate(input)?;
    conn.execute(
        "INSERT INTO repos (name, path, remote_url, group_id, default_branch, pinned)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            input.name.trim(),
            input.path,
            input.remote_url,
            input.group_id,
            input.default_branch.trim(),
            input.pinned
        ],
    )
    .map_err(|e| map_unique(e, &input.path))?;
    get_repo(conn, conn.last_insert_rowid())
}

pub fn update_repo(conn: &Connection, id: i64, input: &RepoInput) -> Result<Repo> {
    validate(input)?;
    let changed = conn
        .execute(
            "UPDATE repos SET name = ?2, path = ?3, remote_url = ?4, group_id = ?5,
                              default_branch = ?6, pinned = ?7
             WHERE id = ?1",
            params![
                id,
                input.name.trim(),
                input.path,
                input.remote_url,
                input.group_id,
                input.default_branch.trim(),
                input.pinned
            ],
        )
        .map_err(|e| map_unique(e, &input.path))?;
    if changed == 0 {
        return Err(StoreError::NotFound("repositório"));
    }
    get_repo(conn, id)
}

pub fn set_pinned(conn: &Connection, id: i64, pinned: bool) -> Result<()> {
    let changed = conn.execute(
        "UPDATE repos SET pinned = ?2 WHERE id = ?1",
        params![id, pinned],
    )?;
    if changed == 0 {
        return Err(StoreError::NotFound("repositório"));
    }
    Ok(())
}

/// Remove só o cadastro (e, por cascata, status, comandos e recentes). Nunca a pasta.
pub fn delete_repo(conn: &Connection, id: i64) -> Result<()> {
    let changed = conn.execute("DELETE FROM repos WHERE id = ?1", [id])?;
    if changed == 0 {
        return Err(StoreError::NotFound("repositório"));
    }
    Ok(())
}

pub fn list_groups(conn: &Connection) -> Result<Vec<Group>> {
    let mut stmt =
        conn.prepare("SELECT id, name, sort_order FROM groups ORDER BY sort_order, name")?;
    let groups = stmt
        .query_map([], |r| {
            Ok(Group {
                id: r.get(0)?,
                name: r.get(1)?,
                sort_order: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(groups)
}

pub fn create_group(conn: &Connection, name: &str) -> Result<Group> {
    let name = name.trim();
    if name.is_empty() {
        return Err(StoreError::Invalid(
            "o nome do grupo não pode ficar vazio".into(),
        ));
    }
    conn.execute(
        "INSERT INTO groups (name, sort_order)
         VALUES (?1, (SELECT COALESCE(MAX(sort_order), -1) + 1 FROM groups))",
        [name],
    )?;
    let id = conn.last_insert_rowid();
    Ok(conn.query_row(
        "SELECT id, name, sort_order FROM groups WHERE id = ?1",
        [id],
        |r| {
            Ok(Group {
                id: r.get(0)?,
                name: r.get(1)?,
                sort_order: r.get(2)?,
            })
        },
    )?)
}

pub fn rename_group(conn: &Connection, id: i64, name: &str) -> Result<()> {
    let name = name.trim();
    if name.is_empty() {
        return Err(StoreError::Invalid(
            "o nome do grupo não pode ficar vazio".into(),
        ));
    }
    let changed = conn.execute(
        "UPDATE groups SET name = ?2 WHERE id = ?1",
        params![id, name],
    )?;
    if changed == 0 {
        return Err(StoreError::NotFound("grupo"));
    }
    Ok(())
}

/// Remove o grupo; os repos dele ficam sem grupo.
pub fn delete_group(conn: &Connection, id: i64) -> Result<()> {
    let changed = conn.execute("DELETE FROM groups WHERE id = ?1", [id])?;
    if changed == 0 {
        return Err(StoreError::NotFound("grupo"));
    }
    Ok(())
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "usada pelo agendador do fetch na T14")
)]
pub fn get_setting(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
            r.get(0)
        })
        .optional()?)
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

pub fn all_settings(conn: &Connection) -> Result<BTreeMap<String, String>> {
    let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
    let map = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conn() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(&dir.path().join("t.db")).unwrap();
        (dir, conn)
    }

    fn input(name: &str, path: &str) -> RepoInput {
        RepoInput {
            name: name.into(),
            path: path.into(),
            remote_url: Some(format!("git@github.com:empresa/{name}.git")),
            group_id: None,
            default_branch: "main".into(),
            pinned: false,
        }
    }

    #[test]
    fn cria_lista_edita_e_remove_repo() {
        let (_d, conn) = conn();
        let repo = create_repo(&conn, &input("crm-api", "C:/r/crm-api")).unwrap();
        assert_eq!(repo.name, "crm-api");
        assert!(!repo.pinned);

        let group = create_group(&conn, "CRM").unwrap();
        let mut changed = input("CRM API", "C:/r/crm-api");
        changed.group_id = Some(group.id);
        changed.default_branch = "master".into();
        changed.pinned = true;
        let repo = update_repo(&conn, repo.id, &changed).unwrap();
        assert_eq!(
            (
                repo.name.as_str(),
                repo.group_id,
                repo.default_branch.as_str(),
                repo.pinned
            ),
            ("CRM API", Some(group.id), "master", true)
        );

        assert_eq!(list_repos(&conn).unwrap().len(), 1);
        delete_repo(&conn, repo.id).unwrap();
        assert!(list_repos(&conn).unwrap().is_empty());
        assert!(matches!(
            delete_repo(&conn, repo.id),
            Err(StoreError::NotFound(_))
        ));
    }

    #[test]
    fn caminho_duplicado_vira_erro_de_dominio() {
        let (_d, conn) = conn();
        create_repo(&conn, &input("a", "C:/r/a")).unwrap();
        let err = create_repo(&conn, &input("b", "C:/r/a")).unwrap_err();
        assert!(matches!(err, StoreError::DuplicatePath(p) if p == "C:/r/a"));
    }

    #[test]
    fn nome_vazio_e_invalido() {
        let (_d, conn) = conn();
        let err = create_repo(&conn, &input("  ", "C:/r/a")).unwrap_err();
        assert!(matches!(err, StoreError::Invalid(_)));
    }

    #[test]
    fn grupos_ganham_ordem_crescente_e_podem_ser_renomeados() {
        let (_d, conn) = conn();
        let a = create_group(&conn, "Data Lake").unwrap();
        let b = create_group(&conn, "CRM").unwrap();
        assert_eq!((a.sort_order, b.sort_order), (0, 1));
        rename_group(&conn, b.id, "CRM e Vendas").unwrap();
        let names: Vec<_> = list_groups(&conn)
            .unwrap()
            .into_iter()
            .map(|g| g.name)
            .collect();
        assert_eq!(names, ["Data Lake", "CRM e Vendas"]);
    }

    #[test]
    fn remover_grupo_mantem_os_repos() {
        let (_d, conn) = conn();
        let g = create_group(&conn, "CRM").unwrap();
        let mut i = input("crm-api", "C:/r/crm-api");
        i.group_id = Some(g.id);
        let repo = create_repo(&conn, &i).unwrap();
        delete_group(&conn, g.id).unwrap();
        assert_eq!(get_repo(&conn, repo.id).unwrap().group_id, None);
    }

    #[test]
    fn configuracoes_leem_e_gravam() {
        let (_d, conn) = conn();
        assert_eq!(
            get_setting(&conn, "fetch.cron").unwrap().as_deref(),
            Some("0 */2 * * *")
        );
        set_setting(&conn, "fetch.cron", "0 * * * *").unwrap();
        set_setting(&conn, "nova.chave", "x").unwrap();
        let all = all_settings(&conn).unwrap();
        assert_eq!(all["fetch.cron"], "0 * * * *");
        assert_eq!(all["nova.chave"], "x");
    }
}
