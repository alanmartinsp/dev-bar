//! Repos e git: chamadas ao `git` instalado, status e fetch dos repos.

pub mod inspect;
pub mod pull;
pub mod remote;
pub mod status;
#[cfg(test)]
pub mod testutil;

use std::path::Path;

use crate::process;

#[derive(Debug, thiserror::Error)]
pub enum GitError {
    #[error("o `git` não foi encontrado no PATH")]
    NotInstalled,
    #[error("a pasta não existe: {0}")]
    MissingFolder(String),
    #[error("`git {args}` falhou: {stderr}")]
    Failed { args: String, stderr: String },
    #[error("não foi possível rodar o git: {0}")]
    Io(std::io::Error),
}

/// Roda `git -C <dir> <args>` sem janela de console e devolve a saída padrão
/// sem a quebra de linha final.
pub fn run<S: AsRef<str>>(dir: &Path, args: &[S]) -> Result<String, GitError> {
    if !dir.is_dir() {
        return Err(GitError::MissingFolder(dir.display().to_string()));
    }
    let args: Vec<&str> = args.iter().map(AsRef::as_ref).collect();
    let output = process::hidden_command("git")
        .arg("-C")
        .arg(dir)
        .args(&args)
        .output()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => GitError::NotInstalled,
            _ => GitError::Io(e),
        })?;
    if !output.status.success() {
        return Err(GitError::Failed {
            args: args.join(" "),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .trim_end_matches(['\r', '\n'])
        .to_string())
}
