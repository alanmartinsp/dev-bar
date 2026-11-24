//! Abrir o Windows Terminal na pasta do repo (T06).
//!
//! Cada repo tem a sua janela nomeada (`wt -w dev-bar-<repo> -d <pasta>`).
//! Se a janela já existe, o próprio `wt` abre uma aba nova nela. O shell da
//! aba vem das configurações (perfil padrão, Git Bash, PowerShell, cmd...).

use std::path::{Path, PathBuf};

use crate::apps::{Shell, ShellKind};
use crate::process;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("a pasta não existe: {0}")]
    MissingFolder(String),
    #[error("o Windows Terminal (`wt`) não foi encontrado")]
    NotInstalled,
    #[error("{0} não foi encontrado; escolha outro terminal em Configurações")]
    MissingShell(&'static str),
    #[error("não foi possível abrir o Windows Terminal: {0}")]
    Launch(std::io::Error),
}

pub fn open(folder: &Path, shell: &Shell) -> Result<(), Error> {
    open_with(folder, shell, &[])
}

/// Abre o terminal na pasta e, se houver, roda os comandos do repo em ordem
/// (T33) numa sessão do shell que continua aberta.
pub fn open_with(folder: &Path, shell: &Shell, commands: &[String]) -> Result<(), Error> {
    if !folder.is_dir() {
        return Err(Error::MissingFolder(folder.display().to_string()));
    }
    if shell.kind != ShellKind::Default && shell.program.is_none() {
        return Err(Error::MissingShell(shell_name(shell.kind)));
    }
    let name = folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();

    let args = wt_args(&window_name(&name), folder, shell, commands);
    process::spawn_detached("wt", args).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            Error::NotInstalled
        } else {
            Error::Launch(e)
        }
    })
}

fn shell_name(kind: ShellKind) -> &'static str {
    match kind {
        ShellKind::Default => "o Windows Terminal",
        ShellKind::GitBash => "o Git Bash",
        ShellKind::PowerShell => "o Windows PowerShell",
        ShellKind::Pwsh => "o PowerShell 7",
        ShellKind::Cmd => "o Prompt de Comando",
    }
}

/// Argumentos do `wt`: a janela, a pasta e a linha de comando do shell.
///
/// Sem comandos, abre só o shell. Com comandos, roda todos em ordem e deixa a
/// sessão aberta (`-NoExit` no PowerShell, `exec bash` no Git Bash, `/k` no
/// cmd). O perfil padrão do Windows Terminal roda os comandos no PowerShell.
fn wt_args(window: &str, folder: &Path, shell: &Shell, commands: &[String]) -> Vec<String> {
    let mut args = vec![
        "-w".to_string(),
        window.to_string(),
        "-d".to_string(),
        escape_wt(&folder.to_string_lossy()),
    ];
    let commands: Vec<&str> = commands
        .iter()
        .map(|c| c.trim())
        .filter(|c| !c.is_empty())
        .collect();
    let program = |default: &str| {
        let p = shell
            .program
            .clone()
            .unwrap_or_else(|| PathBuf::from(default));
        escape_wt(&p.to_string_lossy())
    };
    let run = !commands.is_empty();
    let line: Vec<String> = match shell.kind {
        ShellKind::Default if !run => vec![],
        ShellKind::Default | ShellKind::PowerShell | ShellKind::Pwsh => {
            let exe = match shell.kind {
                ShellKind::Pwsh => program("pwsh.exe"),
                ShellKind::PowerShell => program("powershell.exe"),
                _ => "powershell".into(),
            };
            let mut line = vec![exe, "-NoLogo".into()];
            if run {
                line.extend([
                    "-NoExit".into(),
                    "-Command".into(),
                    escape_wt(&commands.join("; ")),
                ]);
            }
            line
        }
        ShellKind::GitBash => {
            let mut line = vec![program("bash.exe"), "--login".into(), "-i".into()];
            if run {
                let script = format!("{}; exec bash --login -i", commands.join("; "));
                line.extend(["-c".into(), escape_wt(&script)]);
            }
            line
        }
        ShellKind::Cmd => {
            let mut line = vec![program("cmd.exe")];
            if run {
                line.extend(["/k".into(), escape_wt(&commands.join(" & "))]);
            }
            line
        }
    };
    args.extend(line);
    args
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

    fn shell(kind: ShellKind, program: Option<&str>) -> Shell {
        Shell {
            kind,
            program: program.map(PathBuf::from),
        }
    }

    const DEFAULT: Shell = Shell {
        kind: ShellKind::Default,
        program: None,
    };

    fn cmds() -> Vec<String> {
        vec![
            "docker compose up -d".to_string(),
            "npm run dev".to_string(),
        ]
    }

    #[test]
    fn sem_comandos_so_abre_a_pasta() {
        assert_eq!(
            wt_args("dev-bar-x", Path::new(r"C:\r\x"), &DEFAULT, &[]),
            ["-w", "dev-bar-x", "-d", r"C:\r\x"]
        );
    }

    #[test]
    fn git_bash_sem_comandos() {
        let bash = shell(ShellKind::GitBash, Some(r"C:\Git\bin\bash.exe"));
        assert_eq!(
            wt_args("dev-bar-x", Path::new(r"C:\r\x"), &bash, &[]),
            [
                "-w",
                "dev-bar-x",
                "-d",
                r"C:\r\x",
                r"C:\Git\bin\bash.exe",
                "--login",
                "-i"
            ]
        );
    }

    #[test]
    fn git_bash_roda_comandos_e_continua_aberto() {
        let bash = shell(ShellKind::GitBash, Some(r"C:\Git\bin\bash.exe"));
        let args = wt_args("dev-bar-x", Path::new(r"C:\r\x"), &bash, &cmds());
        assert_eq!(
            &args[4..],
            [
                r"C:\Git\bin\bash.exe",
                "--login",
                "-i",
                "-c",
                r"docker compose up -d\; npm run dev\; exec bash --login -i"
            ]
        );
    }

    #[test]
    fn cmd_roda_comandos_com_k() {
        let cmd = shell(ShellKind::Cmd, Some(r"C:\Windows\System32\cmd.exe"));
        let args = wt_args("dev-bar-x", Path::new(r"C:\r\x"), &cmd, &cmds());
        assert_eq!(
            &args[4..],
            [
                r"C:\Windows\System32\cmd.exe",
                "/k",
                "docker compose up -d & npm run dev"
            ]
        );
    }

    #[test]
    fn shell_nao_instalado_da_erro() {
        let dir = std::env::temp_dir();
        let err = open(&dir, &shell(ShellKind::Pwsh, None)).unwrap_err();
        assert!(matches!(err, Error::MissingShell(_)));
    }

    #[test]
    fn comandos_rodam_em_ordem_no_powershell() {
        assert_eq!(
            wt_args("dev-bar-x", Path::new(r"C:\r\x"), &DEFAULT, &cmds()),
            [
                "-w",
                "dev-bar-x",
                "-d",
                r"C:\r\x",
                "powershell",
                "-NoLogo",
                "-NoExit",
                "-Command",
                r"docker compose up -d\; npm run dev"
            ]
        );
    }

    #[test]
    fn pasta_inexistente_da_erro() {
        let err = open(Path::new("Z:/nao/existe/dev-bar"), &DEFAULT).unwrap_err();
        assert!(matches!(err, Error::MissingFolder(_)));
    }

    /// Teste manual com o Windows Terminal real:
    /// `DEV_BAR_TEST_REPO=<pasta> cargo test -- --ignored abre_terminal_real`
    #[test]
    #[ignore]
    fn abre_terminal_real() {
        let path = std::env::var("DEV_BAR_TEST_REPO").expect("defina DEV_BAR_TEST_REPO");
        open(Path::new(&path), &DEFAULT).unwrap();
    }
}
