//! Operações de cadastro sobre o banco: repos, grupos e configurações.

use std::collections::BTreeMap;

use rusqlite::{params, Connection, ErrorCode, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::git::remote;
use crate::git::status::{LastCommit, RepoStatus, State};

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
    /// Link da página definido pelo usuário; `None` usa o derivado do remoto.
    pub page_url: Option<String>,
    /// Link derivado do remoto (calculado na leitura, não gravado).
    pub default_page_url: Option<String>,
    pub group_id: Option<i64>,
    pub default_branch: String,
    pub pinned: bool,
    pub created_at: String,
    /// A pasta deixou de existir no disco (calculado na leitura, não gravado).
    pub missing: bool,
}

impl Repo {
    /// Página do repo no navegador: a definida pelo usuário ou a do remoto.
    pub fn page(&self) -> Option<&str> {
        self.page_url
            .as_deref()
            .or(self.default_page_url.as_deref())
    }
}

/// Dados editáveis de um repositório (cadastro e edição).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct RepoInput {
    pub name: String,
    pub path: String,
    pub remote_url: Option<String>,
    /// Vazio ou `None` usa o link derivado do remoto.
    #[serde(default)]
    pub page_url: Option<String>,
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
    "id, name, path, remote_url, group_id, default_branch, pinned, created_at, page_url";

fn repo_from_row(row: &Row<'_>) -> rusqlite::Result<Repo> {
    let remote_url: Option<String> = row.get(3)?;
    Ok(Repo {
        id: row.get(0)?,
        name: row.get(1)?,
        path: row.get(2)?,
        default_page_url: remote_url.as_deref().and_then(remote::web_url),
        remote_url,
        page_url: row.get(8)?,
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

/// Normaliza o link da página: vazio vira `None` e sem esquema ganha
/// `https://`. Só aceita http(s), porque o link é aberto pelo sistema.
fn normalize_page_url(value: Option<&str>) -> Result<Option<String>> {
    let Some(url) = value.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    let url = if url.contains("://") {
        url.to_string()
    } else {
        format!("https://{url}")
    };
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"));
    let host = rest
        .and_then(|r| r.split(['/', '?', '#']).next())
        .unwrap_or_default();
    // `git@host:org/repo` é um remoto, não uma página.
    let is_remote = host.contains('@');
    if host.is_empty() || is_remote || url.chars().any(char::is_whitespace) {
        return Err(StoreError::Invalid(
            "o link da página deve ser um endereço http(s), como https://bitbucket.org/time/repo"
                .into(),
        ));
    }
    Ok(Some(url))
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
    let page_url = normalize_page_url(input.page_url.as_deref())?;
    conn.execute(
        "INSERT INTO repos (name, path, remote_url, group_id, default_branch, pinned, page_url)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            input.name.trim(),
            input.path,
            input.remote_url,
            input.group_id,
            input.default_branch.trim(),
            input.pinned,
            page_url
        ],
    )
    .map_err(|e| map_unique(e, &input.path))?;
    get_repo(conn, conn.last_insert_rowid())
}

pub fn update_repo(conn: &Connection, id: i64, input: &RepoInput) -> Result<Repo> {
    validate(input)?;
    let page_url = normalize_page_url(input.page_url.as_deref())?;
    let changed = conn
        .execute(
            "UPDATE repos SET name = ?2, path = ?3, remote_url = ?4, group_id = ?5,
                              default_branch = ?6, pinned = ?7, page_url = ?8
             WHERE id = ?1",
            params![
                id,
                input.name.trim(),
                input.path,
                input.remote_url,
                input.group_id,
                input.default_branch.trim(),
                input.pinned,
                page_url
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

/// Último status conhecido de um repo, como gravado em `repo_status`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StoredStatus {
    pub repo_id: i64,
    #[serde(flatten)]
    pub status: RepoStatus,
    /// Quando foi o último `git fetch` (ISO 8601).
    pub fetched_at: Option<String>,
}

/// Grava o status. Sem `fetched_at`, mantém a data do último fetch.
pub fn save_status(
    conn: &Connection,
    repo_id: i64,
    status: &RepoStatus,
    fetched_at: Option<&str>,
) -> Result<()> {
    let last = status.last_commit.as_ref();
    conn.execute(
        "INSERT INTO repo_status (repo_id, branch, behind, dirty_files, state, last_commit_sha,
                                  last_commit_msg, last_commit_at, fetched_at, error)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
         ON CONFLICT (repo_id) DO UPDATE SET
            branch = excluded.branch, behind = excluded.behind,
            dirty_files = excluded.dirty_files, state = excluded.state,
            last_commit_sha = excluded.last_commit_sha,
            last_commit_msg = excluded.last_commit_msg,
            last_commit_at = excluded.last_commit_at,
            fetched_at = COALESCE(excluded.fetched_at, repo_status.fetched_at),
            error = excluded.error",
        params![
            repo_id,
            status.branch,
            status.behind,
            status.dirty_files,
            status.state.as_str(),
            last.map(|c| &c.sha),
            last.map(|c| &c.message),
            last.map(|c| &c.at),
            fetched_at,
            status.error
        ],
    )?;
    Ok(())
}

pub fn load_statuses(conn: &Connection) -> Result<Vec<StoredStatus>> {
    let mut stmt = conn.prepare(
        "SELECT repo_id, branch, behind, dirty_files, state, last_commit_sha, last_commit_msg,
                last_commit_at, fetched_at, error
         FROM repo_status",
    )?;
    let rows = stmt
        .query_map([], |r| {
            let sha: Option<String> = r.get(5)?;
            let state: String = r.get(4)?;
            Ok(StoredStatus {
                repo_id: r.get(0)?,
                status: RepoStatus {
                    branch: r.get(1)?,
                    behind: r.get(2)?,
                    dirty_files: r.get(3)?,
                    state: State::parse(&state).unwrap_or(State::EmDia),
                    last_commit: match sha {
                        Some(sha) => Some(LastCommit {
                            sha,
                            message: r.get::<_, Option<String>>(6)?.unwrap_or_default(),
                            at: r.get::<_, Option<String>>(7)?.unwrap_or_default(),
                        }),
                        None => None,
                    },
                    error: r.get(9)?,
                },
                fetched_at: r.get(8)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// Quantas trocas o histórico guarda.
const MAX_SWITCHES: i64 = 200;

/// Registra uma troca para o repo, que passa a ser o projeto atual.
pub fn record_switch(conn: &Connection, repo_id: i64) -> Result<()> {
    conn.execute(
        "INSERT INTO recent_switches (repo_id) VALUES (?1)",
        [repo_id],
    )?;
    conn.execute(
        "DELETE FROM recent_switches WHERE id NOT IN
            (SELECT id FROM recent_switches ORDER BY switched_at DESC, id DESC LIMIT ?1)",
        [MAX_SWITCHES],
    )?;
    Ok(())
}

/// Projeto atual: o último repo aberto pela barra.
pub fn current_repo_id(conn: &Connection) -> Result<Option<i64>> {
    Ok(conn
        .query_row(
            "SELECT repo_id FROM recent_switches ORDER BY switched_at DESC, id DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()?)
}

/// Repos distintos usados mais recentemente, do mais novo para o mais antigo.
pub fn recent_repo_ids(conn: &Connection, limit: usize, exclude: Option<i64>) -> Result<Vec<i64>> {
    let mut stmt = conn.prepare(
        "SELECT repo_id FROM recent_switches
         WHERE repo_id IS NOT ?1
         GROUP BY repo_id
         ORDER BY MAX(switched_at) DESC, MAX(id) DESC
         LIMIT ?2",
    )?;
    let ids = stmt
        .query_map(params![exclude, limit as i64], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(ids)
}

/// Comandos rodados no terminal ao trocar para o repo, em ordem (T33).
pub fn repo_commands(conn: &Connection, repo_id: i64) -> Result<Vec<String>> {
    let mut stmt = conn
        .prepare("SELECT command FROM repo_commands WHERE repo_id = ?1 ORDER BY sort_order, id")?;
    let commands = stmt
        .query_map([repo_id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(commands)
}

/// Substitui os comandos do repo pela lista dada (linhas vazias são ignoradas).
pub fn set_repo_commands(conn: &mut Connection, repo_id: i64, commands: &[String]) -> Result<()> {
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM repo_commands WHERE repo_id = ?1", [repo_id])?;
    for (i, command) in commands
        .iter()
        .map(|c| c.trim())
        .filter(|c| !c.is_empty())
        .enumerate()
    {
        tx.execute(
            "INSERT INTO repo_commands (repo_id, command, sort_order) VALUES (?1, ?2, ?3)",
            params![repo_id, command, i as i64],
        )?;
    }
    tx.commit()?;
    Ok(())
}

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
            page_url: None,
            group_id: None,
            default_branch: "main".into(),
            pinned: false,
        }
    }

    #[test]
    fn pagina_do_repo_usa_o_remoto_ate_o_usuario_definir_outra() {
        let (_d, conn) = conn();
        let mut data = input("crm-api", "C:/r/crm-api");
        let repo = create_repo(&conn, &data).unwrap();
        assert_eq!(repo.page_url, None);
        assert_eq!(repo.page(), Some("https://github.com/empresa/crm-api"));

        data.page_url = Some(" bitbucket.org/time/crm ".into());
        let repo = update_repo(&conn, repo.id, &data).unwrap();
        assert_eq!(repo.page(), Some("https://bitbucket.org/time/crm"));

        data.page_url = Some("".into());
        let repo = update_repo(&conn, repo.id, &data).unwrap();
        assert_eq!(repo.page(), Some("https://github.com/empresa/crm-api"));
    }

    #[test]
    fn pagina_do_repo_so_aceita_http() {
        for url in [
            "file:///C:/Windows/system32/calc.exe",
            "git@bitbucket.org:time/crm.git",
            "ssh://git@bitbucket.org/time/crm.git",
            "https://",
            "https://bitbucket.org/meu repo",
        ] {
            assert!(normalize_page_url(Some(url)).is_err(), "{url}");
        }
        assert!(normalize_page_url(Some("http://git.empresa:7990/projects/X")).is_ok());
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

    fn status(state: State, behind: u32) -> RepoStatus {
        RepoStatus {
            branch: Some("main".into()),
            behind,
            dirty_files: 0,
            state,
            last_commit: Some(LastCommit {
                sha: "a3f9c1".into(),
                message: "fix: retry no Glue".into(),
                at: "2026-11-19T10:00:00-03:00".into(),
            }),
            error: None,
        }
    }

    #[test]
    fn grava_e_le_o_status_mantendo_a_data_do_fetch() {
        let (_d, conn) = conn();
        let repo = create_repo(&conn, &input("a", "C:/r/a")).unwrap();
        save_status(
            &conn,
            repo.id,
            &status(State::Atras, 12),
            Some("2026-11-23T10:00:00Z"),
        )
        .unwrap();
        // Recalculado sem fetch: a data do último fetch continua a mesma.
        save_status(&conn, repo.id, &status(State::EmDia, 0), None).unwrap();
        let all = load_statuses(&conn).unwrap();
        assert_eq!(
            all,
            [StoredStatus {
                repo_id: repo.id,
                status: status(State::EmDia, 0),
                fetched_at: Some("2026-11-23T10:00:00Z".into()),
            }]
        );
    }

    #[test]
    fn recentes_e_projeto_atual() {
        let (_d, conn) = conn();
        let ids: Vec<i64> = ["a", "b", "c", "d", "e"]
            .iter()
            .map(|n| {
                create_repo(&conn, &input(n, &format!("C:/r/{n}")))
                    .unwrap()
                    .id
            })
            .collect();
        for id in [ids[0], ids[1], ids[2], ids[0], ids[3], ids[4]] {
            record_switch(&conn, id).unwrap();
        }
        assert_eq!(current_repo_id(&conn).unwrap(), Some(ids[4]));
        // Distintos, do mais recente ao mais antigo, sem o atual.
        assert_eq!(
            recent_repo_ids(&conn, 4, Some(ids[4])).unwrap(),
            [ids[3], ids[0], ids[2], ids[1]]
        );
    }

    #[test]
    fn historico_de_trocas_e_limitado() {
        let (_d, conn) = conn();
        let repo = create_repo(&conn, &input("a", "C:/r/a")).unwrap();
        for _ in 0..(MAX_SWITCHES + 20) {
            record_switch(&conn, repo.id).unwrap();
        }
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM recent_switches", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, MAX_SWITCHES);
    }

    #[test]
    fn comandos_do_repo_em_ordem() {
        let (_d, mut conn) = conn();
        let repo = create_repo(&conn, &input("a", "C:/r/a")).unwrap();
        let cmds = vec![
            "docker compose up -d".to_string(),
            "  ".to_string(),
            ".venv\\Scripts\\activate".to_string(),
        ];
        set_repo_commands(&mut conn, repo.id, &cmds).unwrap();
        assert_eq!(
            repo_commands(&conn, repo.id).unwrap(),
            ["docker compose up -d", ".venv\\Scripts\\activate"]
        );
        set_repo_commands(&mut conn, repo.id, &["npm run dev".to_string()]).unwrap();
        assert_eq!(repo_commands(&conn, repo.id).unwrap(), ["npm run dev"]);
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
