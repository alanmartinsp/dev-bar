//! Validação de uma pasta escolhida no cadastro (T10): é repo git? Qual o
//! remoto e a branch padrão?

use std::path::{Path, PathBuf};

use serde::Serialize;

use super::remote;
use super::{run, GitError};

/// Branches que o cadastro oferece como padrão.
const CANDIDATES: [&str; 2] = ["main", "master"];

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FolderInfo {
    /// Raiz do repositório (pode ser acima da pasta escolhida).
    pub path: String,
    /// Nome sugerido: o nome da pasta raiz.
    pub name: String,
    pub remote_url: Option<String>,
    /// Página do repo derivada do remoto.
    pub default_page_url: Option<String>,
    /// Branch padrão detectada pelo `origin/HEAD`, ou `main`/`master` se existir.
    pub default_branch: Option<String>,
    /// Quais de `main` e `master` existem em `origin`.
    pub remote_branches: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum InspectError {
    #[error("esta pasta não é um repositório git")]
    NotARepo,
    #[error(transparent)]
    Git(#[from] GitError),
}

pub fn inspect(folder: &Path) -> Result<FolderInfo, InspectError> {
    let root = match run(folder, &["rev-parse", "--show-toplevel"]) {
        Ok(root) => PathBuf::from(root.replace('/', std::path::MAIN_SEPARATOR_STR)),
        Err(GitError::Failed { .. }) => return Err(InspectError::NotARepo),
        Err(e) => return Err(e.into()),
    };
    let name = root
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let remote_url = run(&root, &["remote", "get-url", "origin"]).ok();

    let remote_branches: Vec<String> = CANDIDATES
        .iter()
        .filter(|b| {
            run(
                &root,
                &[
                    "rev-parse",
                    "--verify",
                    "--quiet",
                    &format!("refs/remotes/origin/{b}"),
                ],
            )
            .is_ok()
        })
        .map(|b| b.to_string())
        .collect();

    let default_branch = run(
        &root,
        &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"],
    )
    .ok()
    .and_then(|r| r.strip_prefix("origin/").map(str::to_string))
    .or_else(|| remote_branches.first().cloned());

    Ok(FolderInfo {
        path: root.display().to_string(),
        name,
        default_page_url: remote_url.as_deref().and_then(remote::web_url),
        remote_url,
        default_branch,
        remote_branches,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::testutil::{git, Fixture};

    #[test]
    fn detecta_raiz_remoto_e_branch_main() {
        let f = Fixture::new("main");
        let sub = f.work.join("src");
        std::fs::create_dir_all(&sub).unwrap();
        let info = inspect(&sub).unwrap();
        assert_eq!(
            Path::new(&info.path).canonicalize().unwrap(),
            f.work.canonicalize().unwrap()
        );
        assert_eq!(info.name, "work-repo");
        assert_eq!(info.remote_url.as_deref(), f.origin.to_str());
        assert_eq!(info.default_branch.as_deref(), Some("main"));
        assert_eq!(info.remote_branches, ["main"]);
    }

    #[test]
    fn detecta_master() {
        let f = Fixture::new("master");
        let info = inspect(&f.work).unwrap();
        assert_eq!(info.default_branch.as_deref(), Some("master"));
    }

    #[test]
    fn sem_origin_head_usa_a_branch_que_existir() {
        let f = Fixture::new("master");
        git(&f.work, &["remote", "set-head", "origin", "--delete"]);
        let info = inspect(&f.work).unwrap();
        assert_eq!(info.default_branch.as_deref(), Some("master"));
    }

    #[test]
    fn pasta_comum_nao_e_repo() {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(inspect(dir.path()), Err(InspectError::NotARepo)));
    }
}
