//! Pull seguro (T24) e as regras que o "Sincronizar todos" também usa (T25).
//!
//! Nunca faz pull com mudanças locais, fora da branch padrão ou que não seja
//! fast-forward. Nunca faz stash, reset ou force.

use std::path::Path;

use serde::Serialize;

use super::status::{self, State};
use super::{run, GitError};

/// Por que um pull não é seguro agora.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Blocked {
    #[error("há {files} arquivos alterados; faça commit ou descarte antes do pull")]
    Dirty { files: u32 },
    #[error("rebase, merge ou conflito em andamento")]
    InProgress,
    #[error("o repo está na branch {current}, não na {default}")]
    OtherBranch { current: String, default: String },
    #[error("a {default} local tem commits que a origin/{default} não tem (divergiu); resolva no terminal")]
    Diverged { default: String },
    #[error("{0}")]
    Error(String),
}

impl From<GitError> for Blocked {
    fn from(e: GitError) -> Self {
        Blocked::Error(e.to_string())
    }
}

/// Resultado de um pull bem-sucedido.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pulled {
    /// Commits trazidos (0 quando já estava em dia).
    pub commits: u32,
}

/// Confere, com o estado atual do repo, se um pull seria seguro.
pub fn check(dir: &Path, default_branch: &str) -> Result<(), Blocked> {
    let s = status::compute(dir, default_branch);
    if let Some(error) = s.error.filter(|_| !dir.is_dir()) {
        return Err(Blocked::Error(error));
    }
    match s.state {
        State::Conflito | State::Rebase => return Err(Blocked::InProgress),
        State::Alterado => {
            return Err(Blocked::Dirty {
                files: s.dirty_files,
            })
        }
        State::Atras | State::EmDia => {}
    }
    match s.branch {
        Some(b) if b == default_branch => Ok(()),
        other => Err(Blocked::OtherBranch {
            current: other.unwrap_or_else(|| "(HEAD destacado)".into()),
            default: default_branch.into(),
        }),
    }
}

/// Busca o remoto e avança a branch padrão por fast-forward, se for seguro.
pub fn pull(dir: &Path, default_branch: &str) -> Result<Pulled, Blocked> {
    check(dir, default_branch)?;
    run(dir, &["fetch", "--quiet", "origin"])?;
    fast_forward(dir, default_branch)
}

/// Avança para `origin/<branch padrão>` sem buscar de novo (o fetch já foi feito).
/// Repete as checagens, porque o repo pode ter mudado desde o fetch.
pub fn fast_forward(dir: &Path, default_branch: &str) -> Result<Pulled, Blocked> {
    check(dir, default_branch)?;
    let upstream = format!("origin/{default_branch}");
    let behind: u32 = run(dir, &["rev-list", "--count", &format!("HEAD..{upstream}")])?
        .trim()
        .parse()
        .unwrap_or(0);
    if behind == 0 {
        return Ok(Pulled { commits: 0 });
    }
    // Fast-forward só é possível se o HEAD for ancestral do remoto.
    if run(dir, &["merge-base", "--is-ancestor", "HEAD", &upstream]).is_err() {
        return Err(Blocked::Diverged {
            default: default_branch.into(),
        });
    }
    run(dir, &["merge", "--ff-only", "--quiet", &upstream])?;
    Ok(Pulled { commits: behind })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::testutil::{commit, git, Fixture};

    fn head(dir: &Path) -> String {
        git(dir, &["rev-parse", "HEAD"])
    }

    #[test]
    fn repo_limpo_e_atrasado_fica_em_dia() {
        let f = Fixture::new("main");
        f.push_upstream("main", 3);
        assert_eq!(pull(&f.work, "main"), Ok(Pulled { commits: 3 }));
        assert_eq!(status::compute(&f.work, "main").state, State::EmDia);
    }

    #[test]
    fn repo_em_dia_nao_muda() {
        let f = Fixture::new("main");
        assert_eq!(pull(&f.work, "main"), Ok(Pulled { commits: 0 }));
    }

    #[test]
    fn mudancas_locais_bloqueiam_e_nada_muda() {
        let f = Fixture::new("main");
        f.push_upstream("main", 1);
        std::fs::write(f.work.join("README.md"), "mexido\n").unwrap();
        let before = head(&f.work);
        assert_eq!(pull(&f.work, "main"), Err(Blocked::Dirty { files: 1 }));
        assert_eq!(head(&f.work), before);
        assert_eq!(
            std::fs::read_to_string(f.work.join("README.md")).unwrap(),
            "mexido\n",
            "a mudança local continua lá"
        );
    }

    #[test]
    fn outra_branch_bloqueia() {
        let f = Fixture::new("main");
        git(&f.work, &["checkout", "-q", "-b", "feat/x"]);
        f.push_upstream("main", 1);
        let before = head(&f.work);
        assert!(matches!(
            pull(&f.work, "main"),
            Err(Blocked::OtherBranch { current, .. }) if current == "feat/x"
        ));
        assert_eq!(head(&f.work), before);
    }

    #[test]
    fn divergente_bloqueia_sem_merge() {
        let f = Fixture::new("main");
        commit(&f.work, "local.txt", "commit local não publicado");
        f.push_upstream("main", 1);
        let before = head(&f.work);
        assert!(matches!(
            pull(&f.work, "main"),
            Err(Blocked::Diverged { .. })
        ));
        assert_eq!(head(&f.work), before);
    }

    #[test]
    fn rebase_em_andamento_bloqueia() {
        let f = Fixture::new("main");
        std::fs::create_dir_all(f.work.join(".git").join("rebase-merge")).unwrap();
        assert_eq!(pull(&f.work, "main"), Err(Blocked::InProgress));
    }
}
