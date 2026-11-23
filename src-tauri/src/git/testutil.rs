// Utilitário só de testes; nem toda função é usada por todos os módulos.
#![allow(dead_code)]

//! Repos git de verdade em diretório temporário, para os testes de integração.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Roda git numa pasta e falha o teste se der erro.
pub fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=Teste",
            "-c",
            "user.email=teste@example.com",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.autocrlf=false",
        ])
        .args(args)
        .output()
        .expect("git instalado");
    assert!(
        out.status.success(),
        "git {args:?} falhou: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Cria um commit novo com um arquivo alterado.
pub fn commit(dir: &Path, file: &str, message: &str) {
    let path = dir.join(file);
    let previous = std::fs::read_to_string(&path).unwrap_or_default();
    std::fs::write(&path, format!("{previous}{message}\n")).unwrap();
    git(dir, &["add", file]);
    git(dir, &["commit", "-q", "-m", message]);
}

/// Origem (bare) e uma cópia de trabalho clonada dela, com 1 commit em `branch`.
pub struct Fixture {
    pub _dir: tempfile::TempDir,
    pub origin: PathBuf,
    pub work: PathBuf,
    /// Segunda cópia, para simular commits de outras pessoas na origem.
    pub other: PathBuf,
}

impl Fixture {
    pub fn new(branch: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let origin = dir.path().join("origin.git");
        let seed = dir.path().join("seed");
        std::fs::create_dir_all(&seed).unwrap();
        git(
            dir.path(),
            &["init", "-q", "--bare", "-b", branch, "origin.git"],
        );
        git(&seed, &["init", "-q", "-b", branch]);
        commit(&seed, "README.md", "primeiro commit");
        git(
            &seed,
            &["remote", "add", "origin", origin.to_str().unwrap()],
        );
        git(&seed, &["push", "-q", "origin", branch]);

        let work = dir.path().join("work-repo");
        let other = dir.path().join("other");
        git(
            dir.path(),
            &["clone", "-q", origin.to_str().unwrap(), "work-repo"],
        );
        git(
            dir.path(),
            &["clone", "-q", origin.to_str().unwrap(), "other"],
        );
        Self {
            _dir: dir,
            origin,
            work,
            other,
        }
    }

    /// Publica `n` commits na origem a partir da segunda cópia.
    pub fn push_upstream(&self, branch: &str, n: usize) {
        for i in 0..n {
            commit(&self.other, "upstream.txt", &format!("upstream {i}"));
        }
        git(&self.other, &["push", "-q", "origin", branch]);
    }
}
