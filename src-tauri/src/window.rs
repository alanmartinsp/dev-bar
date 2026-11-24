//! Janela e atalho: janela da ilha sempre no topo e atalhos globais.
//!
//! A pílula fica escondida e só aparece quando o cursor passa sobre a área
//! dela no topo da tela. Escondida, a janela não bloqueia nenhum clique.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

use crate::db::{store, Db};

/// Rótulo da janela da ilha (definido em `tauri.conf.json`).
pub const MAIN: &str = "main";

/// Evento emitido sempre que o modo da ilha muda.
pub const MODE_EVENT: &str = "island-mode";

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

/// Modo da ilha controlado pelo núcleo. A pílula é o repouso; os outros
/// modos mantêm a ilha visível independentemente do cursor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Pill,
    /// Trocador de projetos, com as ações de cada repo (atalho global ou
    /// clique na pílula).
    Switcher,
    /// Resultado de uma troca de projeto.
    Switching,
    /// Resumo do "Sincronizar todos".
    Notification,
}

impl Mode {
    /// Modo que recebe teclado e fecha quando a ilha perde o foco.
    fn interactive(self) -> bool {
        matches!(self, Mode::Switcher)
    }
}

/// Intervalo de leitura da posição do cursor para mostrar a pílula.
const HOVER_POLL: Duration = Duration::from_millis(100);

/// Tempo com o cursor fora da área antes de esconder a pílula.
const HIDE_DELAY: Duration = Duration::from_millis(400);

/// Retângulo em pixels físicos da tela.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl Rect {
    fn contains(&self, (x, y): (i32, i32)) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

/// Estado da janela compartilhado entre o atalho, os comandos e os eventos da janela.
#[derive(Default)]
pub struct IslandState(Mutex<Inner>);

#[derive(Default)]
struct Inner {
    /// HWND da ilha como inteiro (para uso fora da thread principal).
    hwnd: isize,
    /// Se a janela está visível agora.
    visible: bool,
    /// Área que mostra a pílula quando o cursor passa sobre ela.
    hover_zone: Option<Rect>,
    /// Topo ou borda direita (configuração `island.position`).
    anchor: Anchor,
    mode: Mode,
    /// Última janela de outro app em primeiro plano (HWND como inteiro), para
    /// devolver o foco quando a ilha fecha com `Esc`.
    previous_foreground: Option<isize>,
    /// Erro ao registrar o atalho global, mostrado na pílula.
    shortcut_error: Option<String>,
    /// Pílula desligada pelo atalho (T29): o hover não a mostra.
    pill_hidden: bool,
}

/// Registra (ou limpa) o erro do atalho do trocador, mostrado na pílula.
pub fn set_shortcut_error(app: &AppHandle, error: Option<String>) {
    if let Some(state) = app.try_state::<IslandState>() {
        state.0.lock().unwrap().shortcut_error = error.clone();
    }
    if let Err(e) = app.emit(SHORTCUT_ERROR_EVENT, error) {
        log::error!("falha ao emitir {SHORTCUT_ERROR_EVENT}: {e}");
    }
}

/// Evento com o erro atual do atalho do trocador (`null` quando resolvido).
pub const SHORTCUT_ERROR_EVENT: &str = "shortcut-error";

/// Prepara a janela da ilha: tira do `Alt+Tab`, posiciona no topo do monitor
/// principal e passa a mostrar a pílula só quando o cursor estiver sobre a
/// área dela. Os atalhos globais ficam no módulo `shortcuts`.
pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let win = main_window(app)?;
    platform::make_tool_window(&win)?;

    app.manage(IslandState(Mutex::new(Inner {
        hwnd: platform::hwnd_value(&win)?,
        anchor: anchor_setting(app),
        pill_hidden: setting_is_true(app, PILL_HIDDEN_KEY),
        ..Inner::default()
    })));
    // Tamanho inicial; a interface ajusta ao conteúdo real ao desenhar, e a
    // área de hover acompanha.
    place(&win, PILL_SIZE)?;
    spawn_hover_watch(app.clone());

    let handle = app.clone();
    win.on_window_event(move |event| match event {
        tauri::WindowEvent::Focused(false) => {
            // Clique fora do trocador: volta para a pílula sem
            // mexer no foco, que já foi para onde o usuário clicou.
            let mode = handle.state::<IslandState>().0.lock().unwrap().mode;
            if mode.interactive() {
                set_mode(&handle, Mode::Pill, false);
            }
        }
        tauri::WindowEvent::CloseRequested { api, .. } => {
            // A ilha não fecha com Alt+F4: só "Sair", na bandeja, encerra o app.
            api.prevent_close();
            set_mode(&handle, Mode::Pill, true);
        }
        _ => {}
    });
    Ok(())
}

pub fn main_window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    app.get_webview_window(MAIN)
        .ok_or_else(|| tauri::Error::WindowNotFound)
}

/// Acompanha o cursor e mostra ou esconde a pílula conforme ele entra ou sai
/// da área dela. Fora do modo pílula, a ilha fica sempre visível.
fn spawn_hover_watch(app: AppHandle) {
    std::thread::spawn(move || {
        let mut outside_since: Option<Instant> = None;
        loop {
            std::thread::sleep(HOVER_POLL);
            let state = app.state::<IslandState>();
            let mut inner = state.0.lock().unwrap();
            if let Some(fg) = platform::foreground_window().filter(|h| *h != inner.hwnd) {
                inner.previous_foreground = Some(fg);
            }
            if inner.mode != Mode::Pill {
                outside_since = None;
                continue;
            }
            let inside = !inner.pill_hidden
                && match (inner.hover_zone, platform::cursor_pos()) {
                    (Some(zone), Some(pos)) => zone.contains(pos),
                    _ => false,
                };
            // Tela cheia (T30) só é consultada quando a pílula apareceria ou já
            // está visível: sem custo enquanto o cursor está longe do topo.
            let fullscreen = (inside || inner.visible) && platform::fullscreen_active();
            if inside && !fullscreen {
                outside_since = None;
                if !inner.visible {
                    platform::show_no_activate(inner.hwnd);
                    inner.visible = true;
                }
            } else if inner.visible && fullscreen {
                platform::hide(inner.hwnd);
                inner.visible = false;
                outside_since = None;
            } else if inner.visible {
                let since = *outside_since.get_or_insert_with(Instant::now);
                if since.elapsed() >= HIDE_DELAY {
                    platform::hide(inner.hwnd);
                    inner.visible = false;
                    outside_since = None;
                }
            }
        }
    });
}

/// Muda o modo da ilha e avisa a interface.
///
/// - Fora do modo pílula a ilha fica visível; o trocador também
///   recebem o foco do teclado.
/// - Voltando para a pílula com `restore_focus`, o foco volta para a janela
///   que estava ativa antes (é o caso do `Esc`).
pub fn set_mode(app: &AppHandle, mode: Mode, restore_focus: bool) {
    let (hwnd, previous) = {
        let state = app.state::<IslandState>();
        let mut inner = state.0.lock().unwrap();
        inner.mode = mode;
        if mode != Mode::Pill && !inner.visible {
            platform::show_no_activate(inner.hwnd);
            inner.visible = true;
        }
        (inner.hwnd, inner.previous_foreground)
    };
    if let Err(e) = app.emit(MODE_EVENT, mode) {
        log::error!("falha ao emitir {MODE_EVENT}: {e}");
    }
    if mode.interactive() {
        // O atalho global (ou o clique) torna o dev-bar o processo em primeiro
        // plano, o que permite ao Windows aceitar a ativação da ilha.
        if let Ok(win) = main_window(app) {
            if let Err(e) = platform::activate(&win) {
                log::error!("falha ao ativar a ilha: {e}");
            }
        }
    } else if mode == Mode::Pill && restore_focus {
        if let Some(prev) = previous.filter(|p| *p != hwnd) {
            platform::restore_foreground(prev);
        }
    }
}

/// Chave em `settings` que lembra se a pílula está desligada.
pub const PILL_HIDDEN_KEY: &str = "pill.hidden";

fn setting_is_true(app: &AppHandle, key: &str) -> bool {
    app.state::<Db>()
        .with(|c| store::get_setting(c, key))
        .ok()
        .flatten()
        .is_some_and(|v| v == "true")
}

/// Liga ou desliga a pílula (atalho `Ctrl+Alt+H` e menu da bandeja). Desligada,
/// ela não aparece com o cursor; o atalho do trocador continua funcionando.
pub fn toggle_pill(app: &AppHandle) {
    let hidden = !app.state::<IslandState>().0.lock().unwrap().pill_hidden;
    let value = if hidden { "true" } else { "false" };
    if let Err(e) = app
        .state::<Db>()
        .with(|c| store::set_setting(c, PILL_HIDDEN_KEY, value))
    {
        log::error!("falha ao gravar {PILL_HIDDEN_KEY}: {e}");
    }
    apply_pill_hidden(app, hidden);
    let _ = app.emit(crate::db::commands::SETTINGS_CHANGED, PILL_HIDDEN_KEY);
}

/// Aplica o estado da pílula já gravado em `settings` (atalho, bandeja ou
/// tela de configurações).
pub fn apply_pill_hidden(app: &AppHandle, hidden: bool) {
    {
        let state = app.state::<IslandState>();
        let mut inner = state.0.lock().unwrap();
        inner.pill_hidden = hidden;
        if hidden && inner.mode == Mode::Pill && inner.visible {
            platform::hide(inner.hwnd);
            inner.visible = false;
        }
    }
    let _ = app.emit(PILL_HIDDEN_EVENT, hidden);
}

/// Evento com o novo estado da pílula (`true` = desligada).
pub const PILL_HIDDEN_EVENT: &str = "pill-hidden";

/// Abre o trocador (atalho global ou clique na pílula).
pub fn open_switcher(app: &AppHandle) {
    set_mode(app, Mode::Switcher, false);
}

/// Volta para a pílula sem mexer no foco (ex.: depois de uma troca, quando o
/// foco já foi para o VS Code do repo escolhido).
pub fn back_to_pill(app: &AppHandle) {
    set_mode(app, Mode::Pill, false);
}

/// Pedido da interface para mudar de modo: `expanded` (clique na pílula),
/// `switcher` (botão "Trocar projeto") ou `pill` (fechar; com `Esc`,
/// `restore_focus` devolve o foco à janela anterior).
#[tauri::command]
pub fn set_island_mode(app: AppHandle, mode: Mode, restore_focus: Option<bool>) {
    set_mode(&app, mode, restore_focus.unwrap_or(false));
}

/// `Esc`: volta para a pílula e devolve o foco à janela anterior.
#[tauri::command]
pub fn close_switcher(app: AppHandle) {
    set_mode(&app, Mode::Pill, true);
}

/// Modo atual e erro do atalho, para a interface se sincronizar ao carregar.
#[derive(Serialize)]
pub struct IslandStatus {
    mode: Mode,
    shortcut_error: Option<String>,
}

#[tauri::command]
pub fn island_status(state: tauri::State<'_, IslandState>) -> IslandStatus {
    let inner = state.0.lock().unwrap();
    IslandStatus {
        mode: inner.mode,
        shortcut_error: inner.shortcut_error.clone(),
    }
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

/// Onde a ilha fica na tela (configuração `island.position`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Anchor {
    /// Centralizada no topo.
    #[default]
    Top,
    /// No meio da borda direita.
    Right,
}

impl Anchor {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "top" => Some(Anchor::Top),
            "right" => Some(Anchor::Right),
            _ => None,
        }
    }
}

/// Chave em `settings` com a posição da ilha (`top` ou `right`).
pub const POSITION_KEY: &str = "island.position";

fn anchor_setting(app: &AppHandle) -> Anchor {
    app.try_state::<Db>()
        .and_then(|db| {
            db.with(|c| store::get_setting(c, POSITION_KEY))
                .ok()
                .flatten()
        })
        .and_then(|v| Anchor::parse(&v))
        .unwrap_or_default()
}

/// Área de trabalho do monitor em pixels físicos.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Area {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

/// Redimensiona a ilha e a posiciona conforme a âncora (topo ou direita).
/// No modo pílula, atualiza também a área de hover que a faz aparecer.
pub fn place(win: &WebviewWindow, size: IslandSize) -> tauri::Result<()> {
    let Some(monitor) = win.primary_monitor()?.or(win.current_monitor()?) else {
        return Ok(());
    };
    let scale = monitor.scale_factor();
    let work = monitor.work_area();
    let area = Area {
        x: work.position.x,
        y: work.position.y,
        width: work.size.width as i32,
        height: work.size.height as i32,
    };
    let app = win.app_handle();
    let state = app.try_state::<IslandState>();
    let (anchor, mode) = state
        .as_ref()
        .map(|s| {
            let inner = s.0.lock().unwrap();
            (inner.anchor, inner.mode)
        })
        .unwrap_or_default();

    let (x, y, width, height) = layout(anchor, area, size, scale);
    win.set_size(PhysicalSize::new(width, height))?;
    win.set_position(PhysicalPosition::new(x, y))?;

    if mode == Mode::Pill {
        if let Some(state) = state {
            state.0.lock().unwrap().hover_zone =
                Some(hover_zone(anchor, area, x, y, width, height));
        }
    }
    Ok(())
}

/// Reaplica a posição depois de mudar `island.position`, mantendo o tamanho atual.
pub fn reposition(app: &AppHandle) {
    let anchor = anchor_setting(app);
    if let Some(state) = app.try_state::<IslandState>() {
        state.0.lock().unwrap().anchor = anchor;
    }
    let Ok(win) = main_window(app) else { return };
    let (Ok(size), Ok(scale)) = (win.inner_size(), win.scale_factor()) else {
        return;
    };
    let logical = IslandSize {
        width: size.width as f64 / scale,
        height: size.height as f64 / scale,
    };
    if let Err(e) = place(&win, logical) {
        log::error!("falha ao reposicionar a ilha: {e}");
    }
}

/// Posição e tamanho físicos da ilha na área de trabalho.
fn layout(anchor: Anchor, area: Area, size: IslandSize, scale: f64) -> (i32, i32, u32, u32) {
    let width = (size.width * scale).round() as u32;
    let height = (size.height * scale).round() as u32;
    let margin = (TOP_MARGIN * scale).round() as i32;
    match anchor {
        Anchor::Top => (
            area.x + (area.width - width as i32) / 2,
            area.y + margin,
            width,
            height,
        ),
        Anchor::Right => (
            area.x + area.width - width as i32 - margin,
            area.y + (area.height - height as i32) / 2,
            width,
            height,
        ),
    }
}

/// Área que mostra a pílula: a própria pílula mais a faixa entre ela e a
/// borda da tela. Assim basta encostar o cursor na borda (topo ou direita).
fn hover_zone(anchor: Anchor, area: Area, x: i32, y: i32, width: u32, height: u32) -> Rect {
    match anchor {
        Anchor::Top => Rect {
            left: x,
            top: area.y,
            right: x + width as i32,
            bottom: y + height as i32,
        },
        Anchor::Right => Rect {
            left: x,
            top: y,
            right: area.x + area.width,
            bottom: y + height as i32,
        },
    }
}

#[cfg(windows)]
mod platform {
    use tauri::WebviewWindow;
    use windows::Win32::Foundation::{HWND, POINT, RECT};
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::UI::Shell::{
        SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE,
        QUNS_RUNNING_D3D_FULL_SCREEN,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetCursorPos, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect,
        IsIconic, IsWindow, SetForegroundWindow, SetWindowLongPtrW, ShowWindow, ShowWindowAsync,
        GWL_EXSTYLE, SW_HIDE, SW_RESTORE, SW_SHOWNOACTIVATE, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
    };

    fn from_value(value: isize) -> HWND {
        HWND(value as *mut core::ffi::c_void)
    }

    pub fn hwnd_value(win: &WebviewWindow) -> tauri::Result<isize> {
        Ok(win.hwnd()?.0 as isize)
    }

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
    /// Assíncrono: pode ser chamado de qualquer thread sem esperar a janela.
    pub fn show_no_activate(value: isize) {
        // SAFETY: `value` é o HWND da ilha, válido durante toda a execução.
        unsafe {
            let _ = ShowWindowAsync(from_value(value), SW_SHOWNOACTIVATE);
        }
    }

    /// Esconde a janela. Assíncrono, como `show_no_activate`.
    pub fn hide(value: isize) {
        // SAFETY: `value` é o HWND da ilha, válido durante toda a execução.
        unsafe {
            let _ = ShowWindowAsync(from_value(value), SW_HIDE);
        }
    }

    /// Posição do cursor em pixels físicos da tela.
    pub fn cursor_pos() -> Option<(i32, i32)> {
        let mut point = POINT::default();
        // SAFETY: `point` é um ponteiro válido para a saída.
        unsafe { GetCursorPos(&mut point) }
            .ok()
            .map(|_| (point.x, point.y))
    }

    /// Janela em primeiro plano agora, se houver.
    pub fn foreground_window() -> Option<isize> {
        // SAFETY: chamada sem parâmetros; pode retornar nulo.
        let hwnd = unsafe { GetForegroundWindow() };
        (!hwnd.0.is_null()).then_some(hwnd.0 as isize)
    }

    /// Há um app em tela cheia (vídeo, apresentação, jogo)?
    ///
    /// Usa o estado de notificações do Windows e, como reforço, compara a
    /// janela em primeiro plano com o monitor inteiro. Janela só maximizada
    /// não conta: ela deixa a barra de tarefas (ou as bordas) de fora.
    pub fn fullscreen_active() -> bool {
        // SAFETY: consulta sem parâmetros de entrada.
        if let Ok(state) = unsafe { SHQueryUserNotificationState() } {
            if state == QUNS_BUSY
                || state == QUNS_RUNNING_D3D_FULL_SCREEN
                || state == QUNS_PRESENTATION_MODE
            {
                return true;
            }
        }
        // SAFETY: chamadas Win32 com a janela em primeiro plano atual; se ela
        // sumir no meio do caminho, as chamadas apenas falham.
        unsafe {
            let fg = GetForegroundWindow();
            if fg.0.is_null() || is_shell_window(fg) {
                return false;
            }
            let mut rect = RECT::default();
            if GetWindowRect(fg, &mut rect).is_err() {
                return false;
            }
            let monitor = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if !GetMonitorInfoW(monitor, &mut info).as_bool() {
                return false;
            }
            let m = info.rcMonitor;
            rect.left == m.left
                && rect.top == m.top
                && rect.right == m.right
                && rect.bottom == m.bottom
        }
    }

    /// Área de trabalho e barra de tarefas também ocupam o monitor inteiro.
    unsafe fn is_shell_window(hwnd: HWND) -> bool {
        let mut buf = [0u16; 64];
        let n = unsafe { GetClassNameW(hwnd, &mut buf) };
        let class = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
        matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd")
    }

    /// Traz a ilha para o primeiro plano com foco de teclado.
    pub fn activate(win: &WebviewWindow) -> tauri::Result<()> {
        let hwnd = win.hwnd()?;
        // SAFETY: `hwnd` é a janela válida desta aplicação.
        unsafe {
            let _ = SetForegroundWindow(hwnd);
        }
        win.set_focus()
    }

    /// Devolve o primeiro plano a uma janela guardada, se ela ainda existir.
    pub fn restore_foreground(value: isize) {
        let hwnd = from_value(value);
        // SAFETY: `IsWindow` valida o identificador antes de qualquer uso.
        unsafe {
            if !IsWindow(Some(hwnd)).as_bool() {
                return;
            }
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use tauri::WebviewWindow;

    pub fn hwnd_value(_win: &WebviewWindow) -> tauri::Result<isize> {
        Ok(0)
    }

    pub fn make_tool_window(_win: &WebviewWindow) -> tauri::Result<()> {
        Ok(())
    }

    pub fn show_no_activate(_value: isize) {}

    pub fn hide(_value: isize) {}

    pub fn cursor_pos() -> Option<(i32, i32)> {
        None
    }

    pub fn foreground_window() -> Option<isize> {
        None
    }

    pub fn fullscreen_active() -> bool {
        false
    }

    pub fn activate(win: &WebviewWindow) -> tauri::Result<()> {
        win.set_focus()
    }

    pub fn restore_foreground(_value: isize) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL_HD: Area = Area {
        x: 0,
        y: 0,
        width: 1920,
        height: 1040,
    };

    #[test]
    fn area_de_hover_vai_do_topo_da_tela_ate_a_base_da_pilula() {
        // Pílula de 420x44 em 1920 px, 8 px abaixo do topo.
        let (x, y, w, h) = layout(Anchor::Top, FULL_HD, PILL_SIZE, 1.0);
        let zone = hover_zone(Anchor::Top, FULL_HD, x, y, w, h);
        assert!(zone.contains((960, 0)), "encostar no topo da tela mostra");
        assert!(zone.contains((x, 30)));
        assert!(zone.contains((x + 419, 51)), "último pixel da pílula");
        assert!(!zone.contains((x - 1, 20)), "à esquerda da pílula");
        assert!(!zone.contains((x + 420, 20)), "à direita da pílula");
        assert!(!zone.contains((960, 52)), "abaixo da pílula");
    }

    #[test]
    fn centraliza_no_topo_com_escala_100() {
        let (x, y, w, h) = layout(Anchor::Top, FULL_HD, PILL_SIZE, 1.0);
        assert_eq!((w, h), (420, 44));
        assert_eq!(x, (1920 - 420) / 2);
        assert_eq!(y, 8);
    }

    #[test]
    fn centraliza_no_topo_com_escala_150() {
        let area = Area {
            width: 2560,
            ..FULL_HD
        };
        let (x, y, w, h) = layout(Anchor::Top, area, PILL_SIZE, 1.5);
        assert_eq!((w, h), (630, 66));
        assert_eq!(x, (2560 - 630) / 2);
        assert_eq!(y, 12);
    }

    #[test]
    fn respeita_a_origem_da_area_de_trabalho() {
        let area = Area {
            x: -1920,
            y: 40,
            ..FULL_HD
        };
        let (x, y, _, _) = layout(Anchor::Top, area, PILL_SIZE, 1.0);
        assert_eq!(x, -1920 + (1920 - 420) / 2);
        assert_eq!(y, 48);
    }

    #[test]
    fn na_direita_fica_no_meio_da_borda() {
        let pill = IslandSize {
            width: 52.0,
            height: 220.0,
        };
        let (x, y, w, h) = layout(Anchor::Right, FULL_HD, pill, 1.0);
        assert_eq!((w, h), (52, 220));
        assert_eq!(x, 1920 - 52 - 8, "8 px da borda direita");
        assert_eq!(y, (1040 - 220) / 2, "centralizada na vertical");
    }

    #[test]
    fn na_direita_a_area_de_hover_vai_ate_a_borda() {
        let pill = IslandSize {
            width: 52.0,
            height: 220.0,
        };
        let (x, y, w, h) = layout(Anchor::Right, FULL_HD, pill, 1.0);
        let zone = hover_zone(Anchor::Right, FULL_HD, x, y, w, h);
        assert!(
            zone.contains((1919, 520)),
            "encostar na borda direita mostra"
        );
        assert!(zone.contains((x, y)), "canto da pílula");
        assert!(!zone.contains((x - 1, 520)), "à esquerda da pílula");
        assert!(!zone.contains((1919, y - 1)), "acima da pílula");
        assert!(!zone.contains((1919, y + 220)), "abaixo da pílula");
    }

    #[test]
    fn posicao_le_os_valores_da_configuracao() {
        assert_eq!(Anchor::parse("top"), Some(Anchor::Top));
        assert_eq!(Anchor::parse("right"), Some(Anchor::Right));
        assert_eq!(Anchor::parse("left"), None);
    }

    /// Manual: `cargo test -- --ignored tela_cheia_agora --nocapture`.
    #[test]
    #[ignore]
    fn tela_cheia_agora() {
        println!("tela cheia agora: {}", platform::fullscreen_active());
    }

    #[test]
    fn modo_serializa_em_minusculas() {
        assert_eq!(
            serde_json::to_string(&Mode::Switcher).unwrap(),
            "\"switcher\""
        );
        assert_eq!(serde_json::to_string(&Mode::Pill).unwrap(), "\"pill\"");
    }
}
