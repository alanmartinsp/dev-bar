//! Cálculo do status de um repo (T13), sem fazer fetch.
//!
//! O status é sempre comparado com `origin/<branch padrão>`, mesmo quando o
//! repo está em outra branch. Só um status aparece na barra, pela prioridade
//! conflito > rebase > alterado > atrás > em dia.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{run, GitError};

/// Os 5 status do PRD (mesmos valores da coluna `repo_status.state`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    EmDia,
    Atras,
    Alterado,
    Rebase,
    Conflito,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            State::EmDia => "em_dia",
            State::Atras => "atras",
            State::Alterado => "alterado",
            State::Rebase => "rebase",
            State::Conflito => "conflito",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "em_dia" => State::EmDia,
            "atras" => State::Atras,
            "alterado" => State::Alterado,
            "rebase" => State::Rebase,
            "conflito" => State::Conflito,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastCommit {
    pub sha: String,
    pub message: String,
    /// Data do commit em ISO 8601.
    pub at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoStatus {
    /// Branch atual; `None` com HEAD destacado.
    pub branch: Option<String>,
    /// Commits de `origin/<branch padrão>` que faltam no HEAD.
    pub behind: u32,
    /// Arquivos alterados, novos ou em conflito.
    pub dirty_files: u32,
    pub state: State,
    pub last_commit: Option<LastCommit>,
    /// Erro ao calcular (pasta apagada, branch padrão inexistente...).
    pub error: Option<String>,
}

impl RepoStatus {
    fn failed(error: String) -> Self {
        Self {
            branch: None,
            behind: 0,
            dirty_files: 0,
            state: State::EmDia,
            last_commit: None,
            error: Some(error),
        }
    }
}

/// Resultado da leitura do `git status --porcelain=v2 --branch`.
#[derive(Debug, Default, PartialEq, Eq)]
struct Porcelain {
    branch: Option<String>,
    dirty_files: u32,
    conflicts: u32,
}

fn parse_porcelain(output: &str) -> Porcelain {
    let mut p = Porcelain::default();
    for line in output.lines() {
        if let Some(head) = line.strip_prefix("# branch.head ") {
            p.branch = (head != "(detached)").then(|| head.to_string());
        } else if line.starts_with("u ") {
            p.conflicts += 1;
            p.dirty_files += 1;
        } else if line.starts_with("1 ") || line.starts_with("2 ") || line.starts_with("? ") {
            p.dirty_files += 1;
        }
    }
    p
}

/// Escolhe o status único pela prioridade do PRD.
fn resolve(conflicts: u32, in_progress: bool, dirty_files: u32, behind: u32) -> State {
    if conflicts > 0 {
        State::Conflito
    } else if in_progress {
        State::Rebase
    } else if dirty_files > 0 {
        State::Alterado
    } else if behind > 0 {
        State::Atras
    } else {
        State::EmDia
    }
}

/// Rebase ou merge em andamento (resolvendo os caminhos com `--git-path`,
/// para funcionar também em worktrees).
fn operation_in_progress(dir: &Path) -> Result<bool, GitError> {
    let paths = run(
        dir,
        &[
            "rev-parse",
            "--git-path",
            "rebase-merge",
            "--git-path",
            "rebase-apply",
            "--git-path",
            "MERGE_HEAD",
        ],
    )?;
    Ok(paths.lines().any(|p| {
        let p = Path::new(p.trim());
        if p.is_absolute() {
            p.exists()
        } else {
            dir.join(p).exists()
        }
    }))
}

fn last_commit(dir: &Path) -> Option<LastCommit> {
    let out = run(dir, &["log", "-1", "--format=%h%x1f%s%x1f%cI"]).ok()?;
    let mut parts = out.splitn(3, '\u{1f}');
    Some(LastCommit {
        sha: parts.next()?.to_string(),
        message: parts.next()?.to_string(),
        at: parts.next()?.to_string(),
    })
}

/// Calcula o status do repo em `dir` contra `origin/<default_branch>`.
/// Nunca falha: problemas viram `RepoStatus::error`.
pub fn compute(dir: &Path, default_branch: &str) -> RepoStatus {
    if !dir.is_dir() {
        return RepoStatus::failed("a pasta do repositório não existe mais".into());
    }
    let porcelain = match run(
        dir,
        &[
            "--no-optional-locks",
            "status",
            "--porcelain=v2",
            "--branch",
        ],
    ) {
        Ok(out) => parse_porcelain(&out),
        Err(e) => return RepoStatus::failed(e.to_string()),
    };
    let in_progress = operation_in_progress(dir).unwrap_or(false);

    let upstream = format!("origin/{default_branch}");
    let (behind, error) = match run(dir, &["rev-list", "--count", &format!("HEAD..{upstream}")]) {
        Ok(n) => (n.trim().parse().unwrap_or(0), None),
        Err(_) => (
            0,
            Some(format!(
                "{upstream} não existe: confira a branch padrão ou o remoto"
            )),
        ),
    };

    RepoStatus {
        state: resolve(
            porcelain.conflicts,
            in_progress,
            porcelain.dirty_files,
            behind,
        ),
        branch: porcelain.branch,
        behind,
        dirty_files: porcelain.dirty_files,
        last_commit: last_commit(dir),
        error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::testutil::{commit, git, Fixture};

    #[test]
    fn le_o_porcelain_v2() {
        let out = "# branch.oid abc\n# branch.head feat/x\n1 .M N... 100644 100644 100644 a b src/a.rs\n? novo.txt\nu UU N... 1 2 3 4 a b c conflito.rs\n";
        assert_eq!(
            parse_porcelain(out),
            Porcelain {
                branch: Some("feat/x".into()),
                dirty_files: 3,
                conflicts: 1
            }
        );
        assert_eq!(parse_porcelain("# branch.head (detached)\n").branch, None);
    }

    #[test]
    fn prioridade_dos_status() {
        assert_eq!(resolve(1, true, 5, 3), State::Conflito);
        assert_eq!(resolve(0, true, 5, 3), State::Rebase);
        assert_eq!(resolve(0, false, 5, 3), State::Alterado);
        assert_eq!(resolve(0, false, 0, 3), State::Atras);
        assert_eq!(resolve(0, false, 0, 0), State::EmDia);
    }

    #[test]
    fn repo_em_dia() {
        let f = Fixture::new("main");
        let s = compute(&f.work, "main");
        assert_eq!(s.state, State::EmDia);
        assert_eq!(s.branch.as_deref(), Some("main"));
        assert_eq!(s.error, None);
        let last = s.last_commit.unwrap();
        assert_eq!(last.message, "primeiro commit");
    }

    #[test]
    fn repo_atras_depois_do_fetch() {
        let f = Fixture::new("master");
        f.push_upstream("master", 3);
        assert_eq!(compute(&f.work, "master").state, State::EmDia, "sem fetch");
        git(&f.work, &["fetch", "-q", "origin"]);
        let s = compute(&f.work, "master");
        assert_eq!((s.state, s.behind), (State::Atras, 3));
    }

    #[test]
    fn feature_branch_compara_com_a_branch_padrao() {
        let f = Fixture::new("main");
        git(&f.work, &["checkout", "-q", "-b", "feat/x"]);
        commit(&f.work, "feat.txt", "trabalho na feature");
        f.push_upstream("main", 2);
        git(&f.work, &["fetch", "-q", "origin"]);
        let s = compute(&f.work, "main");
        assert_eq!(s.branch.as_deref(), Some("feat/x"));
        assert_eq!((s.state, s.behind), (State::Atras, 2));
    }

    #[test]
    fn alterado_vence_atras() {
        let f = Fixture::new("main");
        f.push_upstream("main", 1);
        git(&f.work, &["fetch", "-q", "origin"]);
        std::fs::write(f.work.join("README.md"), "mexido\n").unwrap();
        std::fs::write(f.work.join("novo.txt"), "x\n").unwrap();
        let s = compute(&f.work, "main");
        assert_eq!((s.state, s.dirty_files, s.behind), (State::Alterado, 2, 1));
    }

    #[test]
    fn rebase_em_andamento() {
        let f = Fixture::new("main");
        std::fs::create_dir_all(f.work.join(".git").join("rebase-merge")).unwrap();
        assert_eq!(compute(&f.work, "main").state, State::Rebase);
    }

    #[test]
    fn conflito_de_merge() {
        let f = Fixture::new("main");
        commit(&f.work, "README.md", "linha local");
        commit(&f.other, "README.md", "linha remota");
        git(&f.other, &["push", "-q", "origin", "main"]);
        git(&f.work, &["fetch", "-q", "origin"]);
        let merge = std::process::Command::new("git")
            .args(["-C", f.work.to_str().unwrap()])
            // Sem autor o merge falha antes do conflito (máquina sem git configurado).
            .args([
                "-c",
                "user.name=Teste",
                "-c",
                "user.email=teste@example.com",
            ])
            .args(["merge", "origin/main"])
            .output()
            .unwrap();
        assert!(!merge.status.success(), "o merge deveria ter conflito");
        assert_eq!(compute(&f.work, "main").state, State::Conflito);
    }

    #[test]
    fn branch_padrao_inexistente_vira_erro() {
        let f = Fixture::new("main");
        let s = compute(&f.work, "master");
        assert!(s.error.unwrap().contains("origin/master"));
    }

    #[test]
    fn pasta_apagada_vira_erro() {
        let s = compute(Path::new("Z:/nao/existe"), "main");
        assert!(s.error.is_some());
    }

    #[test]
    fn estado_ida_e_volta_como_texto() {
        for s in [
            State::EmDia,
            State::Atras,
            State::Alterado,
            State::Rebase,
            State::Conflito,
        ] {
            assert_eq!(State::parse(s.as_str()), Some(s));
        }
    }
}
