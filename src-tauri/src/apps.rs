//! Aplicativos usados nas ações rápidas: qual editor abre o projeto e qual
//! shell roda no terminal.
//!
//! Detecta o que está instalado (pastas de instalação padrão e o PATH) e lê a
//! escolha gravada nas configurações (`editor.default`, `editor.custom_path`,
//! `terminal.default`).

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::db::{store, Db};

pub const EDITOR_KEY: &str = "editor.default";
pub const EDITOR_PATH_KEY: &str = "editor.custom_path";
pub const TERMINAL_KEY: &str = "terminal.default";

/// Valor de `editor.default` que usa o programa de `editor.custom_path`.
pub const CUSTOM_EDITOR: &str = "custom";

/// Editor da família do VS Code (mesma linha de comando e mesmo título).
pub struct EditorKind {
    pub id: &'static str,
    pub label: &'static str,
    /// Pasta de instalação dentro de `%LOCALAPPDATA%\Programs` ou `%ProgramFiles%`.
    dir: &'static str,
    /// Linha de comando dentro da pasta de instalação.
    cli: &'static str,
    /// Executável da janela (para reconhecer as janelas abertas).
    pub exe: &'static str,
    /// Sufixo que o editor põe no título da janela.
    pub title_suffix: &'static str,
}

pub const EDITORS: &[EditorKind] = &[
    EditorKind {
        id: "vscode",
        label: "VS Code",
        dir: "Microsoft VS Code",
        cli: r"bin\code.cmd",
        exe: "code.exe",
        title_suffix: " - Visual Studio Code",
    },
    EditorKind {
        id: "vscode-insiders",
        label: "VS Code Insiders",
        dir: "Microsoft VS Code Insiders",
        cli: r"bin\code-insiders.cmd",
        exe: "code - insiders.exe",
        title_suffix: " - Visual Studio Code - Insiders",
    },
    EditorKind {
        id: "cursor",
        label: "Cursor",
        dir: "cursor",
        cli: r"resources\app\bin\cursor.cmd",
        exe: "cursor.exe",
        title_suffix: " - Cursor",
    },
    EditorKind {
        id: "windsurf",
        label: "Windsurf",
        dir: "Windsurf",
        cli: r"bin\windsurf.cmd",
        exe: "windsurf.exe",
        title_suffix: " - Windsurf",
    },
];

/// Shell aberto dentro do Windows Terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellKind {
    /// Perfil padrão do Windows Terminal.
    Default,
    GitBash,
    PowerShell,
    Pwsh,
    Cmd,
}

pub const TERMINALS: &[(&str, &str, ShellKind)] = &[
    (
        "windows-terminal",
        "Perfil padrão do Windows Terminal",
        ShellKind::Default,
    ),
    ("git-bash", "Git Bash", ShellKind::GitBash),
    ("powershell", "Windows PowerShell", ShellKind::PowerShell),
    ("pwsh", "PowerShell 7", ShellKind::Pwsh),
    ("cmd", "Prompt de Comando", ShellKind::Cmd),
];

/// Uma opção da lista de editores ou terminais nas configurações.
#[derive(Debug, Clone, Serialize)]
pub struct AppChoice {
    pub id: String,
    pub label: String,
    /// Caminho encontrado; `None` quando não está instalado.
    pub path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppsInfo {
    pub editors: Vec<AppChoice>,
    pub terminals: Vec<AppChoice>,
    /// O Windows Terminal (`wt`) foi encontrado; todos os shells abrem nele.
    pub windows_terminal: bool,
}

/// Editor escolhido, pronto para abrir uma pasta.
#[derive(Debug, Clone)]
pub struct EditorTarget {
    pub label: String,
    /// Programa chamado com a pasta como argumento.
    pub program: PathBuf,
    /// Executável e sufixo de título para focar uma janela já aberta.
    pub window: Option<(&'static str, &'static str)>,
}

/// Shell escolhido, com o executável resolvido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shell {
    pub kind: ShellKind,
    pub program: Option<PathBuf>,
}

fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from)
}

/// Pastas onde instaladores costumam colocar programas.
fn program_roots() -> Vec<PathBuf> {
    [
        env_dir("LOCALAPPDATA").map(|p| p.join("Programs")),
        env_dir("ProgramFiles"),
        env_dir("ProgramFiles(x86)"),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Procura um arquivo nas pastas do PATH.
fn find_in_path(file: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(file))
        .find(|p| p.is_file())
}

fn detect_editor(kind: &EditorKind) -> Option<PathBuf> {
    program_roots()
        .into_iter()
        .map(|root| root.join(kind.dir).join(kind.cli))
        .find(|p| p.is_file())
        .or_else(|| {
            let cli = Path::new(kind.cli).file_name()?.to_str()?;
            find_in_path(cli)
        })
}

fn detect_shell(kind: ShellKind) -> Option<PathBuf> {
    match kind {
        ShellKind::Default => detect_wt(),
        ShellKind::GitBash => program_roots()
            .into_iter()
            .map(|root| root.join(r"Git\bin\bash.exe"))
            .find(|p| p.is_file())
            .or_else(|| {
                // `git.exe` fica em `<Git>\cmd`; o bash, em `<Git>\bin`.
                let git = find_in_path("git.exe")?;
                let bash = git.parent()?.parent()?.join(r"bin\bash.exe");
                bash.is_file().then_some(bash)
            }),
        ShellKind::PowerShell => find_in_path("powershell.exe").or_else(|| {
            let p = env_dir("SystemRoot")?.join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
            p.is_file().then_some(p)
        }),
        ShellKind::Pwsh => program_roots()
            .into_iter()
            .map(|root| root.join(r"PowerShell\7\pwsh.exe"))
            .find(|p| p.is_file())
            .or_else(|| find_in_path("pwsh.exe")),
        ShellKind::Cmd => find_in_path("cmd.exe").or_else(|| {
            let p = env_dir("SystemRoot")?.join(r"System32\cmd.exe");
            p.is_file().then_some(p)
        }),
    }
}

fn detect_wt() -> Option<PathBuf> {
    find_in_path("wt.exe").or_else(|| {
        let p = env_dir("LOCALAPPDATA")?.join(r"Microsoft\WindowsApps\wt.exe");
        p.exists().then_some(p)
    })
}

fn display(p: Option<PathBuf>) -> Option<String> {
    p.map(|p| p.display().to_string())
}

/// Editores e terminais conhecidos, com o caminho de cada um que está instalado.
#[tauri::command]
pub async fn list_apps() -> Result<AppsInfo, String> {
    tauri::async_runtime::spawn_blocking(|| AppsInfo {
        editors: EDITORS
            .iter()
            .map(|e| AppChoice {
                id: e.id.into(),
                label: e.label.into(),
                path: display(detect_editor(e)),
            })
            .collect(),
        terminals: TERMINALS
            .iter()
            .map(|(id, label, kind)| AppChoice {
                id: (*id).into(),
                label: (*label).into(),
                path: display(detect_shell(*kind)),
            })
            .collect(),
        windows_terminal: detect_wt().is_some(),
    })
    .await
    .map_err(|e| e.to_string())
}

/// Seletor de programa para o editor personalizado. `None` quando cancela.
#[tauri::command]
pub async fn pick_program(app: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("Escolher o programa do editor")
            .add_filter("Programas", &["exe", "cmd", "bat"])
            .blocking_pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(picked
        .and_then(|p| p.into_path().ok())
        .map(|p| p.display().to_string()))
}

fn setting(app: &AppHandle, key: &str) -> Option<String> {
    app.state::<Db>()
        .with(|c| store::get_setting(c, key))
        .ok()
        .flatten()
        .filter(|v| !v.trim().is_empty())
}

/// Editor da configuração. Um editor conhecido que não foi encontrado nas
/// pastas padrão é chamado pelo nome, pelo PATH.
pub fn configured_editor(app: &AppHandle) -> Result<EditorTarget, String> {
    let id = setting(app, EDITOR_KEY).unwrap_or_else(|| EDITORS[0].id.into());
    if id == CUSTOM_EDITOR {
        let path =
            setting(app, EDITOR_PATH_KEY).ok_or("escolha o programa do editor em Configurações")?;
        return Ok(custom_editor(PathBuf::from(path)));
    }
    let kind = EDITORS.iter().find(|e| e.id == id).unwrap_or(&EDITORS[0]);
    let program = detect_editor(kind)
        .unwrap_or_else(|| PathBuf::from(Path::new(kind.cli).file_name().unwrap_or_default()));
    Ok(EditorTarget {
        label: kind.label.into(),
        program,
        window: Some((kind.exe, kind.title_suffix)),
    })
}

/// Editor por caminho. Se for um executável da família do VS Code
/// (`Code.exe`, `code-insiders.cmd`...), as janelas abertas também são focadas.
pub fn custom_editor(program: PathBuf) -> EditorTarget {
    let file = program
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let known = EDITORS.iter().find(|e| {
        let cli = Path::new(e.cli)
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        file == e.exe || file == cli
    });
    let label = known.map(|e| e.label.to_string()).unwrap_or_else(|| {
        program
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Editor".into())
    });
    EditorTarget {
        label,
        window: known.map(|e| (e.exe, e.title_suffix)),
        program,
    }
}

/// Shell da configuração (o perfil padrão do Windows Terminal se não houver).
pub fn configured_shell(app: &AppHandle) -> Shell {
    let id = setting(app, TERMINAL_KEY).unwrap_or_default();
    let kind = TERMINALS
        .iter()
        .find(|(t, _, _)| *t == id)
        .map(|(_, _, k)| *k)
        .unwrap_or(ShellKind::Default);
    Shell {
        kind,
        program: match kind {
            ShellKind::Default => None,
            k => detect_shell(k),
        },
    }
}

/// Recusa valores desconhecidos de `editor.default` e `terminal.default`.
pub fn validate(key: &str, value: &str) -> Result<(), String> {
    match key {
        EDITOR_KEY if value != CUSTOM_EDITOR && !EDITORS.iter().any(|e| e.id == value) => {
            Err(format!("editor desconhecido: {value}"))
        }
        EDITOR_PATH_KEY if !value.trim().is_empty() && !Path::new(value.trim()).is_file() => {
            Err(format!("o programa não existe: {value}"))
        }
        TERMINAL_KEY if !TERMINALS.iter().any(|(id, _, _)| *id == value) => {
            Err(format!("terminal desconhecido: {value}"))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valida_editor_e_terminal() {
        assert!(validate(EDITOR_KEY, "vscode-insiders").is_ok());
        assert!(validate(EDITOR_KEY, "custom").is_ok());
        assert!(validate(EDITOR_KEY, "notepad").is_err());
        assert!(validate(TERMINAL_KEY, "git-bash").is_ok());
        assert!(validate(TERMINAL_KEY, "windows-terminal").is_ok());
        assert!(validate(TERMINAL_KEY, "xterm").is_err());
        assert!(validate(EDITOR_PATH_KEY, "").is_ok());
        assert!(validate(EDITOR_PATH_KEY, r"Z:\nao\existe.exe").is_err());
    }

    #[test]
    fn caminho_do_insiders_reconhece_as_janelas() {
        let e = custom_editor(PathBuf::from(
            r"C:\Programs\Microsoft VS Code Insiders\Code - Insiders.exe",
        ));
        assert_eq!(e.label, "VS Code Insiders");
        assert_eq!(
            e.window,
            Some(("code - insiders.exe", " - Visual Studio Code - Insiders"))
        );
    }

    #[test]
    fn caminho_desconhecido_so_abre() {
        let e = custom_editor(PathBuf::from(r"C:\tools\zed\zed.exe"));
        assert_eq!(e.label, "zed");
        assert!(e.window.is_none());
    }

    /// Mostra o que foi detectado neste computador:
    /// `cargo test -- --ignored lista_apps_real --nocapture`
    #[test]
    #[ignore]
    fn lista_apps_real() {
        for e in EDITORS {
            println!("{}: {:?}", e.label, detect_editor(e));
        }
        for (_, label, kind) in TERMINALS {
            println!("{label}: {:?}", detect_shell(*kind));
        }
    }
}
