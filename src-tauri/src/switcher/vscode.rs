//! Focar ou abrir o VS Code de um repo (T05).
//!
//! Procura entre as janelas do VS Code uma cujo título indique a pasta do repo
//! (`<arquivo> - <pasta> - Visual Studio Code`). Se houver exatamente uma, ela
//! vem para frente. Senão, roda `code <pasta>`, que reaproveita a janela já
//! aberta com aquela pasta ou abre uma nova.

use std::path::Path;

use serde::Serialize;

use crate::process;

/// O que foi feito para trazer o VS Code do repo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// A janela já aberta veio para frente.
    Focused,
    /// `code <pasta>` foi executado.
    Opened,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("a pasta não existe: {0}")]
    MissingFolder(String),
    #[error("não foi possível rodar o `code` (o VS Code está no PATH?): {0}")]
    Launch(#[from] std::io::Error),
}

/// Sufixos que o VS Code põe no fim do título da janela.
const APP_SUFFIXES: [&str; 2] = [" - Visual Studio Code - Insiders", " - Visual Studio Code"];

pub fn focus_or_open(folder: &Path) -> Result<Outcome, Error> {
    if !folder.is_dir() {
        return Err(Error::MissingFolder(folder.display().to_string()));
    }
    let name = folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();

    let windows = platform::code_windows();
    let matches: Vec<_> = windows
        .iter()
        .filter(|w| title_matches(&w.title, &name))
        .collect();

    if let [only] = matches.as_slice() {
        if platform::focus(only.hwnd) {
            return Ok(Outcome::Focused);
        }
    }

    // Nenhuma, várias ou falha ao focar: `code <pasta>` reaproveita a janela
    // existente com essa pasta ou abre uma nova.
    process::spawn_detached(code_program(), [folder])?;
    Ok(Outcome::Opened)
}

fn code_program() -> &'static str {
    if cfg!(windows) {
        "code.cmd"
    } else {
        "code"
    }
}

/// Indica se o título de uma janela do VS Code corresponde à pasta `folder`.
///
/// Formatos do título padrão (`window.title`), separados por ` - `:
/// - `<pasta> - Visual Studio Code`
/// - `<arquivo> - <pasta> - Visual Studio Code`
/// - `<arquivo> - <pasta> - <perfil> - Visual Studio Code`
///
/// O arquivo pode vir com `●` (alterado) e a pasta com sufixo de remoto,
/// como `crm-api [WSL: Ubuntu]`.
pub fn title_matches(title: &str, folder: &str) -> bool {
    if folder.is_empty() {
        return false;
    }
    let Some(rest) = APP_SUFFIXES.iter().find_map(|s| title.strip_suffix(s)) else {
        return false;
    };
    let rest = rest.trim_start_matches(['●', ' ']);
    let segments: Vec<&str> = rest.split(" - ").collect();
    let n = segments.len();

    let same = |segment: &str| strip_remote(segment).eq_ignore_ascii_case(folder);
    same(segments[n - 1]) || (n >= 3 && same(segments[n - 2]))
}

/// Remove o sufixo de remoto (`crm-api [WSL: Ubuntu]` → `crm-api`).
fn strip_remote(segment: &str) -> &str {
    match segment.find(" [") {
        Some(i) if segment.ends_with(']') => &segment[..i],
        _ => segment,
    }
}

/// Janela de topo do VS Code.
#[derive(Debug, Clone)]
pub struct CodeWindow {
    pub hwnd: isize,
    pub title: String,
}

#[cfg(windows)]
mod platform {
    use super::{CodeWindow, APP_SUFFIXES};
    use windows::core::{BOOL, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
    use windows::Win32::System::Threading::{
        AttachThreadInput, GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW,
        PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, EnumWindows, GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW,
        GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetForegroundWindow, ShowWindow,
        SW_RESTORE,
    };

    /// Executáveis do VS Code (estável e Insiders).
    const CODE_EXES: [&str; 2] = ["code.exe", "code - insiders.exe"];

    /// Lista as janelas de topo visíveis do VS Code.
    pub fn code_windows() -> Vec<CodeWindow> {
        let mut found: Vec<CodeWindow> = Vec::new();
        // SAFETY: o ponteiro para `found` vive durante toda a chamada síncrona.
        unsafe {
            let _ = EnumWindows(
                Some(collect),
                LPARAM(&mut found as *mut Vec<CodeWindow> as isize),
            );
        }
        found
    }

    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: `lparam` é o `&mut Vec<CodeWindow>` passado em `code_windows`.
        let found = unsafe { &mut *(lparam.0 as *mut Vec<CodeWindow>) };
        if let Some(title) = unsafe { visible_title(hwnd) } {
            if APP_SUFFIXES.iter().any(|s| title.ends_with(s)) && unsafe { is_code_process(hwnd) } {
                found.push(CodeWindow {
                    hwnd: hwnd.0 as isize,
                    title,
                });
            }
        }
        BOOL(1)
    }

    unsafe fn visible_title(hwnd: HWND) -> Option<String> {
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() {
                return None;
            }
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return None;
            }
            let mut buf = vec![0u16; len as usize + 1];
            let n = GetWindowTextW(hwnd, &mut buf);
            Some(String::from_utf16_lossy(&buf[..n as usize]))
        }
    }

    unsafe fn is_code_process(hwnd: HWND) -> bool {
        let mut pid = 0u32;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                return false;
            };
            let mut buf = [0u16; 1024];
            let mut size = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut size,
            )
            .is_ok();
            let _ = CloseHandle(handle);
            if !ok {
                return false;
            }
            let path = String::from_utf16_lossy(&buf[..size as usize]);
            let exe = path.rsplit('\\').next().unwrap_or_default().to_lowercase();
            CODE_EXES.contains(&exe.as_str())
        }
    }

    /// Restaura (se minimizada) e traz a janela para frente.
    ///
    /// Se o Windows recusar o `SetForegroundWindow`, tenta de novo anexando a
    /// entrada à thread da janela em primeiro plano.
    pub fn focus(value: isize) -> bool {
        let hwnd = HWND(value as *mut core::ffi::c_void);
        // SAFETY: chamadas Win32 com um HWND obtido de `EnumWindows`; se a janela
        // tiver sido fechada nesse meio-tempo, as chamadas apenas falham.
        unsafe {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            if SetForegroundWindow(hwnd).as_bool() && GetForegroundWindow() == hwnd {
                return true;
            }

            let foreground = GetForegroundWindow();
            let fg_thread = GetWindowThreadProcessId(foreground, None);
            let me = GetCurrentThreadId();
            let attached = fg_thread != 0
                && fg_thread != me
                && AttachThreadInput(me, fg_thread, true).as_bool();
            let _ = BringWindowToTop(hwnd);
            let _ = SetForegroundWindow(hwnd);
            if attached {
                let _ = AttachThreadInput(me, fg_thread, false);
            }
            GetForegroundWindow() == hwnd
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use super::CodeWindow;

    pub fn code_windows() -> Vec<CodeWindow> {
        Vec::new()
    }

    pub fn focus(_value: isize) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titulo_com_arquivo() {
        assert!(title_matches(
            ".prettierrc.json - dev-bar - Visual Studio Code",
            "dev-bar"
        ));
    }

    #[test]
    fn titulo_sem_arquivo() {
        assert!(title_matches("crm-api - Visual Studio Code", "crm-api"));
    }

    #[test]
    fn titulo_com_arquivo_alterado() {
        assert!(title_matches(
            "● index.ts - crm-api - Visual Studio Code",
            "crm-api"
        ));
    }

    #[test]
    fn titulo_com_perfil() {
        assert!(title_matches(
            "index.ts - crm-api - Trabalho - Visual Studio Code",
            "crm-api"
        ));
    }

    #[test]
    fn titulo_insiders_e_remoto() {
        assert!(title_matches(
            "main.rs - crm-api [WSL: Ubuntu] - Visual Studio Code - Insiders",
            "crm-api"
        ));
    }

    #[test]
    fn ignora_maiusculas_e_minusculas() {
        assert!(title_matches("CRM-API - Visual Studio Code", "crm-api"));
    }

    #[test]
    fn nao_confunde_arquivo_com_pasta() {
        // Arquivo `crm-api` aberto na pasta `outro-repo`.
        assert!(!title_matches(
            "crm-api - outro-repo - Visual Studio Code",
            "crm-api"
        ));
    }

    #[test]
    fn nao_confunde_prefixo_do_nome() {
        assert!(!title_matches("crm-api-v2 - Visual Studio Code", "crm-api"));
    }

    #[test]
    fn ignora_janelas_que_nao_sao_do_vscode() {
        assert!(!title_matches("crm-api - Notepad", "crm-api"));
        assert!(!title_matches("Visual Studio Code", "crm-api"));
    }

    #[test]
    fn pasta_inexistente_da_erro() {
        let err = focus_or_open(Path::new("Z:/nao/existe/dev-bar")).unwrap_err();
        assert!(matches!(err, Error::MissingFolder(_)));
    }

    /// Teste manual com o VS Code real:
    /// `DEV_BAR_TEST_REPO=<pasta> cargo test -- --ignored foca_vscode_real`
    #[test]
    #[ignore]
    fn foca_vscode_real() {
        let path = std::env::var("DEV_BAR_TEST_REPO").expect("defina DEV_BAR_TEST_REPO");
        let outcome = focus_or_open(Path::new(&path)).unwrap();
        println!("resultado: {outcome:?}");
    }
}
