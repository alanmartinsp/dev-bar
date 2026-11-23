//! Janela e atalho: janela da ilha sempre no topo e atalhos globais.

use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

/// Rótulo da janela da ilha (definido em `tauri.conf.json`).
pub const MAIN: &str = "main";

/// Distância, em pixels lógicos, entre o topo da área de trabalho e a ilha.
const TOP_MARGIN: f64 = 8.0;

/// Tamanho da ilha em pixels lógicos (independente da escala de DPI).
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
pub struct IslandSize {
    pub width: f64,
    pub height: f64,
}

/// Tamanho da pílula em repouso.
pub const PILL_SIZE: IslandSize = IslandSize {
    width: 420.0,
    height: 44.0,
};

/// Prepara a janela da ilha: tira do `Alt+Tab`, posiciona no topo do monitor
/// principal e mostra sem roubar o foco da janela ativa.
pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let win = main_window(app)?;
    platform::make_tool_window(&win)?;
    place(&win, PILL_SIZE)?;
    platform::show_without_focus(&win)?;
    Ok(())
}

/// Ajusta a janela ao tamanho do conteúdo do estado atual da ilha.
///
/// A janela tem sempre o tamanho exato do que está desenhado, então não há
/// área transparente bloqueando cliques nas janelas de baixo (T03).
#[tauri::command]
pub fn set_island_size(app: AppHandle, size: IslandSize) -> Result<(), String> {
    if !(size.width > 0.0 && size.height > 0.0) {
        return Err(format!("tamanho inválido: {size:?}"));
    }
    let win = main_window(&app).map_err(|e| e.to_string())?;
    place(&win, size).map_err(|e| e.to_string())
}

pub fn main_window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    app.get_webview_window(MAIN)
        .ok_or_else(|| tauri::Error::WindowNotFound)
}

/// Redimensiona a ilha e a mantém centralizada no topo do monitor principal.
pub fn place(win: &WebviewWindow, size: IslandSize) -> tauri::Result<()> {
    let Some(monitor) = win.primary_monitor()?.or(win.current_monitor()?) else {
        return Ok(());
    };
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let (x, y, width, height) = top_center(
        area.position.x,
        area.position.y,
        area.size.width,
        size,
        scale,
    );
    win.set_size(PhysicalSize::new(width, height))?;
    win.set_position(PhysicalPosition::new(x, y))?;
    Ok(())
}

/// Calcula posição e tamanho físicos da ilha, centralizada no topo da área de trabalho.
fn top_center(
    area_x: i32,
    area_y: i32,
    area_width: u32,
    size: IslandSize,
    scale: f64,
) -> (i32, i32, u32, u32) {
    let width = (size.width * scale).round() as u32;
    let height = (size.height * scale).round() as u32;
    let x = area_x + (area_width as i32 - width as i32) / 2;
    let y = area_y + (TOP_MARGIN * scale).round() as i32;
    (x, y, width, height)
}

#[cfg(windows)]
mod platform {
    use tauri::WebviewWindow;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, ShowWindow, GWL_EXSTYLE, SW_SHOWNOACTIVATE,
        WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
    };

    /// Janela de ferramenta: não aparece na barra de tarefas nem no `Alt+Tab`.
    pub fn make_tool_window(win: &WebviewWindow) -> tauri::Result<()> {
        let hwnd = win.hwnd()?;
        // SAFETY: `hwnd` é a janela válida desta aplicação.
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let style = (style | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
        }
        Ok(())
    }

    /// Mostra a janela sem ativá-la, para não tirar o foco do app em uso.
    pub fn show_without_focus(win: &WebviewWindow) -> tauri::Result<()> {
        let hwnd = win.hwnd()?;
        // SAFETY: `hwnd` é a janela válida desta aplicação.
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod platform {
    use tauri::WebviewWindow;

    pub fn make_tool_window(_win: &WebviewWindow) -> tauri::Result<()> {
        Ok(())
    }

    pub fn show_without_focus(win: &WebviewWindow) -> tauri::Result<()> {
        win.show()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centraliza_no_topo_com_escala_100() {
        let (x, y, w, h) = top_center(0, 0, 1920, PILL_SIZE, 1.0);
        assert_eq!((w, h), (420, 44));
        assert_eq!(x, (1920 - 420) / 2);
        assert_eq!(y, 8);
    }

    #[test]
    fn centraliza_no_topo_com_escala_150() {
        let (x, y, w, h) = top_center(0, 0, 2560, PILL_SIZE, 1.5);
        assert_eq!((w, h), (630, 66));
        assert_eq!(x, (2560 - 630) / 2);
        assert_eq!(y, 12);
    }

    #[test]
    fn respeita_a_origem_da_area_de_trabalho() {
        let (x, y, _, _) = top_center(-1920, 40, 1920, PILL_SIZE, 1.0);
        assert_eq!(x, -1920 + (1920 - 420) / 2);
        assert_eq!(y, 48);
    }
}
