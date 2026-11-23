//! Abrir o Windows Terminal na pasta do repo (T06).
//!
//! Cada repo tem a sua janela nomeada (`wt -w dev-bar-<repo> -d <pasta>`).
//! Se a janela já existe, o próprio `wt` abre uma aba nova nela.

use std::path::Path;

use crate::process;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("a pasta não existe: {0}")]
    MissingFolder(String),
    #[error("o Windows Terminal (`wt`) não foi encontrado")]
    NotInstalled,
    #[error("não foi possível abrir o Windows Terminal: {0}")]
    Launch(std::io::Error),
}

pub fn open(folder: &Path) -> Result<(), Error> {
    if !folder.is_dir() {
        return Err(Error::MissingFolder(folder.display().to_string()));
    }
    let name = folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let folder_arg = escape_wt(&folder.to_string_lossy());

    process::spawn_detached("wt", ["-w", &window_name(&name), "-d", &folder_arg]).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            Error::NotInstalled
        } else {
            Error::Launch(e)
        }
    })
}

/// Nome da janela do terminal para um repo.
///
/// Usa o prefixo `dev-bar-` porque um nome só com números seria tratado pelo
/// `wt` como ID de janela, e troca tudo que não for letra, número, `-` ou `_`.
pub fn window_name(repo: &str) -> String {
    let slug: String = repo
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let slug = slug.trim_matches('-');
    if slug.is_empty() {
        "dev-bar".into()
    } else {
        format!("dev-bar-{slug}")
    }
}

/// `;` separa comandos no `wt` e precisa de escape dentro de argumentos.
fn escape_wt(arg: &str) -> String {
    arg.replace(';', "\\;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nome_simples() {
        assert_eq!(window_name("crm-api"), "dev-bar-crm-api");
    }

    #[test]
    fn nome_numerico_nao_vira_id() {
        assert_eq!(window_name("2024"), "dev-bar-2024");
    }

    #[test]
    fn nome_com_espacos_e_acentos() {
        assert_eq!(window_name("Meu Repo São"), "dev-bar-meu-repo-s-o");
    }

    #[test]
    fn nome_vazio() {
        assert_eq!(window_name("..."), "dev-bar");
    }

    #[test]
    fn escapa_ponto_e_virgula() {
        assert_eq!(escape_wt(r"C:\repos\a;b"), r"C:\repos\a\;b");
    }

    #[test]
    fn pasta_inexistente_da_erro() {
        let err = open(Path::new("Z:/nao/existe/dev-bar")).unwrap_err();
        assert!(matches!(err, Error::MissingFolder(_)));
    }

    /// Teste manual com o Windows Terminal real:
    /// `DEV_BAR_TEST_REPO=<pasta> cargo test -- --ignored abre_terminal_real`
    #[test]
    #[ignore]
    fn abre_terminal_real() {
        let path = std::env::var("DEV_BAR_TEST_REPO").expect("defina DEV_BAR_TEST_REPO");
        open(Path::new(&path)).unwrap();
    }
}
