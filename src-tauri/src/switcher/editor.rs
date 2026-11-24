//! Focar ou abrir o editor de um repo (T05).
//!
//! O editor vem das configurações (VS Code, Insiders, Cursor... ou um caminho
//! próprio). Para os editores da família do VS Code, procura entre as janelas
//! abertas uma cujo título indique a pasta do repo
//! (`<arquivo> - <pasta> - Visual Studio Code`). Se houver exatamente uma, ela
//! vem para frente. Senão, roda `<editor> <pasta>`, que reaproveita a janela já
//! aberta com aquela pasta ou abre uma nova.

use std::path::Path;

use serde::Serialize;

use crate::apps::EditorTarget;
use crate::process;

/// O que foi feito para trazer o editor do repo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// A janela já aberta veio para frente.
    Focused,
    /// `<editor> <pasta>` foi executado.
    Opened,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("a pasta não existe: {0}")]
    MissingFolder(String),
    #[error("não foi possível abrir {program}: {source}")]
    Launch {
        program: String,
        source: std::io::Error,
    },
}

pub fn focus_or_open(folder: &Path, editor: &EditorTarget) -> Result<Outcome, Error> {
    if !folder.is_dir() {
        return Err(Error::MissingFolder(folder.display().to_string()));
    }
    let name = folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();

    if let Some((exe, suffix)) = editor.window {
        let windows = platform::editor_windows(exe, suffix);
        let matches: Vec<_> = windows
            .iter()
            .filter(|w| title_matches(&w.title, &name, suffix))
            .collect();

        if let [only] = matches.as_slice() {
            if platform::focus(only.hwnd) {
                return Ok(Outcome::Focused);
            }
        }
    }

    // Nenhuma, várias ou falha ao focar: `<editor> <pasta>` reaproveita a
    // janela existente com essa pasta ou abre uma nova.
    process::spawn_detached(&editor.program, [folder]).map_err(|source| Error::Launch {
        program: editor.label.clone(),
        source,
    })?;
    Ok(Outcome::Opened)
}

/// Indica se o título de uma janela do editor (terminado em `suffix`)
/// corresponde à pasta `folder`.
///
/// Formatos do título padrão (`window.title`), separados por ` - `:
/// - `<pasta> - Visual Studio Code`
/// - `<arquivo> - <pasta> - Visual Studio Code`
/// - `<arquivo> - <pasta> - <perfil> - Visual Studio Code`
///
/// O arquivo pode vir com `●` (alterado) e a pasta com sufixo de remoto,
/// como `crm-api [WSL: Ubuntu]`.
pub fn title_matches(title: &str, folder: &str, suffix: &str) -> bool {
    if folder.is_empty() {
        return false;
    }
    let Some(rest) = title.strip_suffix(suffix) else {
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

/// Janela de topo do editor.
#[derive(Debug, Clone)]
pub struct EditorWindow {
    pub hwnd: isize,
    pub title: String,
}

#[cfg(windows)]
mod platform {
    use super::EditorWindow;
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

    struct Search<'a> {
        exe: &'a str,
        suffix: &'a str,
        found: Vec<EditorWindow>,
    }

    /// Lista as janelas de topo visíveis do editor (`exe` em minúsculas).
    pub fn editor_windows(exe: &str, suffix: &str) -> Vec<EditorWindow> {
        let mut search = Search {
            exe,
            suffix,
            found: Vec::new(),
        };
        // SAFETY: o ponteiro para `search` vive durante toda a chamada síncrona.
        unsafe {
            let _ = EnumWindows(Some(collect), LPARAM(&mut search as *mut Search as isize));
        }
        search.found
    }

    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: `lparam` é o `&mut Search` passado em `editor_windows`.
        let search = unsafe { &mut *(lparam.0 as *mut Search) };
        if let Some(title) = unsafe { visible_title(hwnd) } {
            if title.ends_with(search.suffix) && unsafe { is_process(hwnd, search.exe) } {
                search.found.push(EditorWindow {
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

    unsafe fn is_process(hwnd: HWND, expected: &str) -> bool {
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
            exe == expected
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
    use super::EditorWindow;

    pub fn editor_windows(_exe: &str, _suffix: &str) -> Vec<EditorWindow> {
        Vec::new()
    }

    pub fn focus(_value: isize) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const CODE: &str = " - Visual Studio Code";
    const INSIDERS: &str = " - Visual Studio Code - Insiders";

    /// Janela do VS Code estável.
    fn code(title: &str, folder: &str) -> bool {
        title_matches(title, folder, CODE)
    }

    #[test]
    fn titulo_com_arquivo() {
        assert!(code(
            ".prettierrc.json - dev-bar - Visual Studio Code",
            "dev-bar"
        ));
    }

    #[test]
    fn titulo_sem_arquivo() {
        assert!(code("crm-api - Visual Studio Code", "crm-api"));
    }

    #[test]
    fn titulo_com_arquivo_alterado() {
        assert!(code("● index.ts - crm-api - Visual Studio Code", "crm-api"));
    }

    #[test]
    fn titulo_com_perfil() {
        assert!(code(
            "index.ts - crm-api - Trabalho - Visual Studio Code",
            "crm-api"
        ));
    }

    #[test]
    fn titulo_insiders_e_remoto() {
        assert!(title_matches(
            "main.rs - crm-api [WSL: Ubuntu] - Visual Studio Code - Insiders",
            "crm-api",
            INSIDERS
        ));
    }

    #[test]
    fn estavel_nao_foca_janela_do_insiders() {
        assert!(!code("crm-api - Visual Studio Code - Insiders", "crm-api"));
    }

    #[test]
    fn ignora_maiusculas_e_minusculas() {
        assert!(code("CRM-API - Visual Studio Code", "crm-api"));
    }

    #[test]
    fn nao_confunde_arquivo_com_pasta() {
        // Arquivo `crm-api` aberto na pasta `outro-repo`.
        assert!(!code(
            "crm-api - outro-repo - Visual Studio Code",
            "crm-api"
        ));
    }

    #[test]
    fn nao_confunde_prefixo_do_nome() {
        assert!(!code("crm-api-v2 - Visual Studio Code", "crm-api"));
    }

    #[test]
    fn ignora_janelas_que_nao_sao_do_vscode() {
        assert!(!code("crm-api - Notepad", "crm-api"));
        assert!(!code("Visual Studio Code", "crm-api"));
    }

    #[test]
    fn pasta_inexistente_da_erro() {
        let editor = crate::apps::custom_editor(PathBuf::from("code.cmd"));
        let err = focus_or_open(Path::new("Z:/nao/existe/dev-bar"), &editor).unwrap_err();
        assert!(matches!(err, Error::MissingFolder(_)));
    }

    /// Teste manual com o VS Code real:
    /// `DEV_BAR_TEST_REPO=<pasta> cargo test -- --ignored foca_editor_real`
    #[test]
    #[ignore]
    fn foca_editor_real() {
        let path = std::env::var("DEV_BAR_TEST_REPO").expect("defina DEV_BAR_TEST_REPO");
        let editor = crate::apps::custom_editor(PathBuf::from("code.cmd"));
        let outcome = focus_or_open(Path::new(&path), &editor).unwrap();
        println!("resultado: {outcome:?}");
    }
}
