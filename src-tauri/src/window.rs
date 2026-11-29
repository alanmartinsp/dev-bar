//! Janela e atalho: janela da barra sempre no topo e atalhos globais.
//!
//! A barra fica escondida e só aparece quando o cursor para sobre a área
//! dela na borda da tela. Escondida, a janela não bloqueia nenhum clique.
//!
//! A barra fica em qualquer ponto de uma das quatro bordas do monitor
//! principal (`island.position` e `island.offset`). A barra pode ser
//! arrastada: ao soltar, ela vai para a borda mais próxima.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

use crate::db::{store, Db};

/// Rótulo da janela da barra (definido em `tauri.conf.json`).
pub const MAIN: &str = "main";

/// Evento emitido sempre que o modo da barra muda.
pub const MODE_EVENT: &str = "island-mode";

/// Distância, em pixels lógicos, entre a borda da área de trabalho e a barra.
const EDGE_MARGIN: f64 = 8.0;

/// Tamanho da barra em pixels lógicos (independente da escala de DPI).
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
pub struct IslandSize {
    pub width: f64,
    pub height: f64,
}

/// Tamanho da barra em repouso.
pub const PILL_SIZE: IslandSize = IslandSize {
    width: 420.0,
    height: 44.0,
};

/// Modo da barra controlado pelo núcleo. Recolhida (`pill`) é o repouso; os outros
/// modos mantêm a barra visível independentemente do cursor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Pill,
    /// Trocador de projetos, com as ações de cada repo (atalho global ou
    /// clique na barra).
    Switcher,
    /// Resultado de uma troca de projeto.
    Switching,
    /// Resumo do "Sincronizar todos".
    Notification,
}

impl Mode {
    /// Modo que recebe teclado e fecha quando a barra perde o foco.
    fn interactive(self) -> bool {
        matches!(self, Mode::Switcher)
    }
}

/// Intervalo de leitura da posição do cursor para mostrar a barra.
const HOVER_POLL: Duration = Duration::from_millis(100);

/// Intervalo de leitura do botão do mouse enquanto a barra é arrastada.
const DRAG_POLL: Duration = Duration::from_millis(30);

/// Tempo com o cursor fora da área antes de esconder a barra.
const HIDE_DELAY: Duration = Duration::from_millis(400);

/// Tempo padrão com o cursor parado na área antes de mostrar a barra.
const DEFAULT_SHOW_DELAY: Duration = Duration::from_millis(300);

/// Quanto tempo a barra fica à mostra pelo atalho "Mostrar a barra" (com o
/// cursor sobre ela, continua à mostra como no hover).
const PEEK_DURATION: Duration = Duration::from_secs(3);

/// Maior atraso aceito em `island.hover_delay`, em milissegundos.
pub const MAX_HOVER_DELAY_MS: u64 = 2000;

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
    /// HWND da barra como inteiro (para uso fora da thread principal).
    hwnd: isize,
    /// Se a janela está visível agora.
    visible: bool,
    /// Área que mostra a barra quando o cursor passa sobre ela.
    hover_zone: Option<Rect>,
    /// Borda e ponto da borda (`island.position` e `island.offset`).
    placement: Placement,
    /// Tempo com o cursor na área antes de mostrar (`island.hover_delay`).
    show_delay: Duration,
    /// A barra está sendo arrastada (o Windows move a janela).
    dragging: bool,
    /// Barra mostrada pelo atalho até este instante.
    peek_until: Option<Instant>,
    mode: Mode,
    /// Última janela de outro app em primeiro plano (HWND como inteiro), para
    /// devolver o foco quando a barra fecha com `Esc`.
    previous_foreground: Option<isize>,
    /// Erro ao registrar o atalho global, mostrado na barra.
    shortcut_error: Option<String>,
    /// Barra desligada pelo atalho (T29): o hover não a mostra.
    pill_hidden: bool,
}

/// Registra (ou limpa) o erro do atalho do trocador, mostrado na barra.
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

/// Prepara a janela da barra: tira do `Alt+Tab`, posiciona no topo do monitor
/// principal e passa a mostrar a barra só quando o cursor estiver sobre a
/// área dela. Os atalhos globais ficam no módulo `shortcuts`.
pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let win = main_window(app)?;
    platform::make_tool_window(&win)?;

    app.manage(IslandState(Mutex::new(Inner {
        hwnd: platform::hwnd_value(&win)?,
        placement: placement_setting(app),
        show_delay: show_delay_setting(app),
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
            // Clique fora do trocador: volta para a barra recolhida sem
            // mexer no foco, que já foi para onde o usuário clicou.
            let mode = handle.state::<IslandState>().0.lock().unwrap().mode;
            if mode.interactive() {
                set_mode(&handle, Mode::Pill, false);
            }
        }
        tauri::WindowEvent::CloseRequested { api, .. } => {
            // A barra não fecha com Alt+F4: só "Sair", na bandeja, encerra o app.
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

/// Acompanha o cursor e mostra ou esconde a barra conforme ele entra ou sai
/// da área dela. Fora do modo recolhido, a barra fica sempre visível.
fn spawn_hover_watch(app: AppHandle) {
    std::thread::spawn(move || {
        let mut outside_since: Option<Instant> = None;
        let mut inside_since: Option<Instant> = None;
        let mut poll = HOVER_POLL;
        loop {
            std::thread::sleep(poll);
            let state = app.state::<IslandState>();
            let mut inner = state.0.lock().unwrap();
            if inner.dragging {
                poll = DRAG_POLL;
                if !platform::primary_button_down() {
                    inner.dragging = false;
                    drop(inner);
                    finish_drag(&app);
                }
                continue;
            }
            poll = HOVER_POLL;
            if let Some(fg) = platform::foreground_window().filter(|h| *h != inner.hwnd) {
                inner.previous_foreground = Some(fg);
            }
            if inner.mode != Mode::Pill {
                outside_since = None;
                inside_since = None;
                continue;
            }
            // Mostrada pelo atalho: fica à mostra até o prazo, sem esperar o
            // cursor (nem o atraso do hover).
            let peeking = inner.peek_until.is_some_and(|t| Instant::now() < t);
            if peeking {
                outside_since = None;
                inside_since = None;
                if !inner.visible {
                    platform::show_no_activate(inner.hwnd);
                    inner.visible = true;
                }
                continue;
            }
            inner.peek_until = None;
            let inside = !inner.pill_hidden
                && match (inner.hover_zone, platform::cursor_pos()) {
                    (Some(zone), Some(pos)) => zone.contains(pos),
                    _ => false,
                };
            // Tela cheia (T30) só é consultada quando a barra apareceria ou já
            // está visível: sem custo enquanto o cursor está longe do topo.
            let fullscreen = (inside || inner.visible) && platform::fullscreen_active();
            if inside && !fullscreen {
                outside_since = None;
                // Só aparece com o cursor parado na área: passar por ela a
                // caminho de outra coisa (abas do navegador) não abre a barra.
                let since = *inside_since.get_or_insert_with(Instant::now);
                if !inner.visible && since.elapsed() >= inner.show_delay {
                    platform::show_no_activate(inner.hwnd);
                    inner.visible = true;
                }
                continue;
            }
            inside_since = None;
            if inner.visible && fullscreen {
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

/// Muda o modo da barra e avisa a interface.
///
/// - Fora do modo recolhido a barra fica visível; o trocador também
///   recebem o foco do teclado.
/// - Voltando para a barra recolhida com `restore_focus`, o foco volta para a janela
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
        // plano, o que permite ao Windows aceitar a ativação da barra.
        if let Ok(win) = main_window(app) {
            if let Err(e) = platform::activate(&win) {
                log::error!("falha ao ativar a barra: {e}");
            }
        }
    } else if mode == Mode::Pill && restore_focus {
        if let Some(prev) = previous.filter(|p| *p != hwnd) {
            platform::restore_foreground(prev);
        }
    }
}

/// Chave em `settings` que lembra se a barra está desligada.
pub const PILL_HIDDEN_KEY: &str = "pill.hidden";

fn setting_is_true(app: &AppHandle, key: &str) -> bool {
    app.state::<Db>()
        .with(|c| store::get_setting(c, key))
        .ok()
        .flatten()
        .is_some_and(|v| v == "true")
}

/// Liga ou desliga a barra (atalho `Ctrl+Alt+H` e menu da bandeja). Desligada,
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

/// Aplica o estado da barra já gravado em `settings` (atalho, bandeja ou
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

/// Atalho "Mostrar a barra": mostra a barra como se o cursor estivesse na
/// área dela, por alguns segundos. Funciona também com a barra desligada.
/// Apertar de novo com ela à mostra esconde.
pub fn peek_pill(app: &AppHandle) {
    let state = app.state::<IslandState>();
    let mut inner = state.0.lock().unwrap();
    if inner.mode != Mode::Pill {
        return;
    }
    if inner.visible && inner.peek_until.is_some() {
        inner.peek_until = None;
        platform::hide(inner.hwnd);
        inner.visible = false;
        return;
    }
    inner.peek_until = Some(Instant::now() + PEEK_DURATION);
    if !inner.visible {
        platform::show_no_activate(inner.hwnd);
        inner.visible = true;
    }
}

/// Evento com o novo estado da barra (`true` = desligada).
pub const PILL_HIDDEN_EVENT: &str = "pill-hidden";

/// Abre o trocador (atalho global ou clique na barra).
pub fn open_switcher(app: &AppHandle) {
    set_mode(app, Mode::Switcher, false);
}

/// Volta para a barra recolhida sem mexer no foco (ex.: depois de uma troca, quando o
/// foco já foi para o VS Code do repo escolhido).
pub fn back_to_pill(app: &AppHandle) {
    set_mode(app, Mode::Pill, false);
}

/// Pedido da interface para mudar de modo: `expanded` (clique na barra),
/// `switcher` (botão "Trocar projeto") ou `pill` (fechar; com `Esc`,
/// `restore_focus` devolve o foco à janela anterior).
#[tauri::command]
pub fn set_island_mode(app: AppHandle, mode: Mode, restore_focus: Option<bool>) {
    set_mode(&app, mode, restore_focus.unwrap_or(false));
}

/// `Esc`: volta para a barra recolhida e devolve o foco à janela anterior.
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

/// Ajusta a janela ao tamanho do conteúdo do estado atual da barra.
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

/// Borda da tela onde a barra fica (configuração `island.position`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Anchor {
    #[default]
    Top,
    Right,
    Bottom,
    Left,
}

impl Anchor {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "top" => Some(Anchor::Top),
            "right" => Some(Anchor::Right),
            "bottom" => Some(Anchor::Bottom),
            "left" => Some(Anchor::Left),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Anchor::Top => "top",
            Anchor::Right => "right",
            Anchor::Bottom => "bottom",
            Anchor::Left => "left",
        }
    }
}

/// Borda e ponto da borda onde fica o centro da barra.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub anchor: Anchor,
    /// Fração da borda (0 = início, 0,5 = meio, 1 = fim), da esquerda para a
    /// direita no topo e na base, de cima para baixo nas laterais.
    pub offset: f64,
}

impl Default for Placement {
    fn default() -> Self {
        Placement {
            anchor: Anchor::Top,
            offset: 0.5,
        }
    }
}

/// Chave em `settings` com a borda da barra (`top`, `right`, `bottom`, `left`).
pub const POSITION_KEY: &str = "island.position";

/// Chave em `settings` com o ponto da borda (`0` a `1`).
pub const OFFSET_KEY: &str = "island.offset";

/// Chave em `settings` com o atraso para mostrar a barra, em milissegundos.
pub const HOVER_DELAY_KEY: &str = "island.hover_delay";

/// Lê o ponto da borda; recusa o que não for um número de 0 a 1.
pub fn parse_offset(value: &str) -> Option<f64> {
    value
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|v| (0.0..=1.0).contains(v))
}

/// Lê o atraso do hover; recusa o que passar de `MAX_HOVER_DELAY_MS`.
pub fn parse_hover_delay(value: &str) -> Option<Duration> {
    value
        .trim()
        .parse::<u64>()
        .ok()
        .filter(|ms| *ms <= MAX_HOVER_DELAY_MS)
        .map(Duration::from_millis)
}

fn setting(app: &AppHandle, key: &str) -> Option<String> {
    app.try_state::<Db>()
        .and_then(|db| db.with(|c| store::get_setting(c, key)).ok().flatten())
}

fn placement_setting(app: &AppHandle) -> Placement {
    let default = Placement::default();
    Placement {
        anchor: setting(app, POSITION_KEY)
            .and_then(|v| Anchor::parse(&v))
            .unwrap_or(default.anchor),
        offset: setting(app, OFFSET_KEY)
            .and_then(|v| parse_offset(&v))
            .unwrap_or(default.offset),
    }
}

fn show_delay_setting(app: &AppHandle) -> Duration {
    setting(app, HOVER_DELAY_KEY)
        .and_then(|v| parse_hover_delay(&v))
        .unwrap_or(DEFAULT_SHOW_DELAY)
}

/// Aplica o `island.hover_delay` já gravado.
pub fn apply_hover_delay(app: &AppHandle) {
    let delay = show_delay_setting(app);
    if let Some(state) = app.try_state::<IslandState>() {
        state.0.lock().unwrap().show_delay = delay;
    }
}

/// Área de trabalho do monitor em pixels físicos.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Area {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

/// Área de trabalho e escala do monitor principal (a barra vive nele).
fn work_area(win: &WebviewWindow) -> tauri::Result<Option<(Area, f64)>> {
    let Some(monitor) = win.primary_monitor()?.or(win.current_monitor()?) else {
        return Ok(None);
    };
    let work = monitor.work_area();
    let area = Area {
        x: work.position.x,
        y: work.position.y,
        width: work.size.width as i32,
        height: work.size.height as i32,
    };
    Ok(Some((area, monitor.scale_factor())))
}

/// Redimensiona a barra e a posiciona conforme a borda e o ponto da borda.
/// No modo recolhido, atualiza também a área de hover que a faz aparecer.
pub fn place(win: &WebviewWindow, size: IslandSize) -> tauri::Result<()> {
    let Some((area, scale)) = work_area(win)? else {
        return Ok(());
    };
    let app = win.app_handle();
    let state = app.try_state::<IslandState>();
    let (placement, mode, dragging) = state
        .as_ref()
        .map(|s| {
            let inner = s.0.lock().unwrap();
            (inner.placement, inner.mode, inner.dragging)
        })
        .unwrap_or_default();

    let (x, y, width, height) = layout(placement, area, size, scale);
    win.set_size(PhysicalSize::new(width, height))?;
    // Durante o arraste quem posiciona é o Windows; só o tamanho acompanha.
    if !dragging {
        win.set_position(PhysicalPosition::new(x, y))?;
    }

    if mode == Mode::Pill {
        if let Some(state) = state {
            state.0.lock().unwrap().hover_zone =
                Some(hover_zone(placement.anchor, area, x, y, width, height));
        }
    }
    Ok(())
}

/// Começa a arrastar a barra (botão do mouse pressionado sobre ela).
///
/// O Windows move a janela; o acompanhamento do cursor percebe quando o botão
/// é solto e leva a barra para a borda mais próxima.
#[tauri::command]
pub fn start_island_drag(app: AppHandle) -> Result<(), String> {
    let win = main_window(&app).map_err(|e| e.to_string())?;
    {
        let state = app.state::<IslandState>();
        let mut inner = state.0.lock().unwrap();
        if inner.mode != Mode::Pill || inner.dragging {
            return Ok(());
        }
        inner.dragging = true;
    }
    win.start_dragging().map_err(|e| {
        app.state::<IslandState>().0.lock().unwrap().dragging = false;
        e.to_string()
    })
}

/// Fim do arraste: grava a borda mais próxima e encaixa a barra nela.
fn finish_drag(app: &AppHandle) {
    let Ok(win) = main_window(app) else { return };
    let hwnd = app.state::<IslandState>().0.lock().unwrap().hwnd;
    let (Some(rect), Ok(Some((area, _)))) = (platform::window_rect(hwnd), work_area(&win)) else {
        reposition(app);
        return;
    };
    let placement = snap(area, rect);
    let saved = app.state::<Db>().with(|c| {
        store::set_setting(c, POSITION_KEY, placement.anchor.as_str())?;
        store::set_setting(c, OFFSET_KEY, &format!("{:.3}", placement.offset))
    });
    if let Err(e) = saved {
        log::error!("falha ao gravar a posição da barra: {e}");
    }
    reposition(app);
    for key in [POSITION_KEY, OFFSET_KEY] {
        let _ = app.emit(crate::db::commands::SETTINGS_CHANGED, key);
    }
    // O arraste do Windows ativa a barra; o foco volta para o app em uso.
    let previous = app
        .state::<IslandState>()
        .0
        .lock()
        .unwrap()
        .previous_foreground;
    if platform::foreground_window() == Some(hwnd) {
        if let Some(prev) = previous.filter(|p| *p != hwnd) {
            platform::restore_foreground(prev);
        }
    }
}

/// Borda mais próxima da janela solta e o ponto dessa borda onde está o
/// centro dela.
fn snap(area: Area, rect: Rect) -> Placement {
    let distances = [
        (Anchor::Top, rect.top - area.y),
        (Anchor::Bottom, area.y + area.height - rect.bottom),
        (Anchor::Left, rect.left - area.x),
        (Anchor::Right, area.x + area.width - rect.right),
    ];
    let anchor = distances
        .iter()
        .min_by_key(|(_, d)| *d)
        .map(|(a, _)| *a)
        .unwrap_or_default();
    let fraction = |center: i32, start: i32, len: i32| {
        if len <= 0 {
            0.5
        } else {
            ((center - start) as f64 / len as f64).clamp(0.0, 1.0)
        }
    };
    let offset = match anchor {
        Anchor::Top | Anchor::Bottom => fraction((rect.left + rect.right) / 2, area.x, area.width),
        Anchor::Left | Anchor::Right => fraction((rect.top + rect.bottom) / 2, area.y, area.height),
    };
    Placement { anchor, offset }
}

/// Reaplica a posição depois de mudar `island.position` ou `island.offset`,
/// mantendo o tamanho atual.
pub fn reposition(app: &AppHandle) {
    let placement = placement_setting(app);
    if let Some(state) = app.try_state::<IslandState>() {
        state.0.lock().unwrap().placement = placement;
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
        log::error!("falha ao reposicionar a barra: {e}");
    }
}

/// Posição e tamanho físicos da barra na área de trabalho.
///
/// O centro da barra fica no ponto da borda (`offset`), sem sair da tela:
/// perto de um canto, a barra (e o trocador, que é maior) encosta no canto.
fn layout(placement: Placement, area: Area, size: IslandSize, scale: f64) -> (i32, i32, u32, u32) {
    let width = (size.width * scale).round() as u32;
    let height = (size.height * scale).round() as u32;
    let margin = (EDGE_MARGIN * scale).round() as i32;
    let along = |start: i32, len: i32, size: u32| {
        let size = size as i32;
        let center = start + (placement.offset * len as f64).round() as i32;
        let max = (start + len - size - margin).max(start + margin);
        (center - size / 2).clamp(start + margin, max)
    };
    let (x, y) = match placement.anchor {
        Anchor::Top => (along(area.x, area.width, width), area.y + margin),
        Anchor::Bottom => (
            along(area.x, area.width, width),
            area.y + area.height - height as i32 - margin,
        ),
        Anchor::Left => (area.x + margin, along(area.y, area.height, height)),
        Anchor::Right => (
            area.x + area.width - width as i32 - margin,
            along(area.y, area.height, height),
        ),
    };
    (x, y, width, height)
}

/// Área que mostra a barra: a própria barra mais a faixa entre ela e a
/// borda da tela. Assim basta encostar o cursor na borda.
fn hover_zone(anchor: Anchor, area: Area, x: i32, y: i32, width: u32, height: u32) -> Rect {
    let pill = Rect {
        left: x,
        top: y,
        right: x + width as i32,
        bottom: y + height as i32,
    };
    match anchor {
        Anchor::Top => Rect {
            top: area.y,
            ..pill
        },
        Anchor::Bottom => Rect {
            bottom: area.y + area.height,
            ..pill
        },
        Anchor::Left => Rect {
            left: area.x,
            ..pill
        },
        Anchor::Right => Rect {
            right: area.x + area.width,
            ..pill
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
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
    use windows::Win32::UI::Shell::{
        SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE,
        QUNS_RUNNING_D3D_FULL_SCREEN,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetCursorPos, GetForegroundWindow, GetSystemMetrics, GetWindowLongPtrW,
        GetWindowRect, IsIconic, IsWindow, SetForegroundWindow, SetWindowLongPtrW, ShowWindow,
        ShowWindowAsync, GWL_EXSTYLE, SM_SWAPBUTTON, SW_HIDE, SW_RESTORE, SW_SHOWNOACTIVATE,
        WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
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
        // SAFETY: `value` é o HWND da barra, válido durante toda a execução.
        unsafe {
            let _ = ShowWindowAsync(from_value(value), SW_SHOWNOACTIVATE);
        }
    }

    /// Esconde a janela. Assíncrono, como `show_no_activate`.
    pub fn hide(value: isize) {
        // SAFETY: `value` é o HWND da barra, válido durante toda a execução.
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

    /// O botão principal do mouse está pressionado? Considera a troca de
    /// botões para canhotos (o `GetAsyncKeyState` lê os botões físicos).
    pub fn primary_button_down() -> bool {
        // SAFETY: consultas sem ponteiros.
        unsafe {
            let key = if GetSystemMetrics(SM_SWAPBUTTON) != 0 {
                VK_RBUTTON
            } else {
                VK_LBUTTON
            };
            (GetAsyncKeyState(key.0 as i32) as u16 & 0x8000) != 0
        }
    }

    /// Retângulo da janela em pixels físicos da tela.
    pub fn window_rect(value: isize) -> Option<super::Rect> {
        let mut rect = RECT::default();
        // SAFETY: `value` é o HWND da barra; `rect` é um ponteiro válido.
        unsafe { GetWindowRect(from_value(value), &mut rect) }
            .ok()
            .map(|_| super::Rect {
                left: rect.left,
                top: rect.top,
                right: rect.right,
                bottom: rect.bottom,
            })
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

    /// Traz a barra para o primeiro plano com foco de teclado.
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

    pub fn primary_button_down() -> bool {
        false
    }

    pub fn window_rect(_value: isize) -> Option<super::Rect> {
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

    const TOP: Placement = Placement {
        anchor: Anchor::Top,
        offset: 0.5,
    };

    const RIGHT: Placement = Placement {
        anchor: Anchor::Right,
        offset: 0.5,
    };

    const VERTICAL_PILL: IslandSize = IslandSize {
        width: 52.0,
        height: 220.0,
    };

    fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        }
    }

    #[test]
    fn area_de_hover_vai_do_topo_da_tela_ate_a_base_da_barra() {
        // Barra de 420x44 em 1920 px, 8 px abaixo do topo.
        let (x, y, w, h) = layout(TOP, FULL_HD, PILL_SIZE, 1.0);
        let zone = hover_zone(Anchor::Top, FULL_HD, x, y, w, h);
        assert!(zone.contains((960, 0)), "encostar no topo da tela mostra");
        assert!(zone.contains((x, 30)));
        assert!(zone.contains((x + 419, 51)), "último pixel da barra");
        assert!(!zone.contains((x - 1, 20)), "à esquerda da barra");
        assert!(!zone.contains((x + 420, 20)), "à direita da barra");
        assert!(!zone.contains((960, 52)), "abaixo da barra");
    }

    #[test]
    fn centraliza_no_topo_com_escala_100() {
        let (x, y, w, h) = layout(TOP, FULL_HD, PILL_SIZE, 1.0);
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
        let (x, y, w, h) = layout(TOP, area, PILL_SIZE, 1.5);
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
        let (x, y, _, _) = layout(TOP, area, PILL_SIZE, 1.0);
        assert_eq!(x, -1920 + (1920 - 420) / 2);
        assert_eq!(y, 48);
    }

    #[test]
    fn na_direita_fica_no_meio_da_borda() {
        let (x, y, w, h) = layout(RIGHT, FULL_HD, VERTICAL_PILL, 1.0);
        assert_eq!((w, h), (52, 220));
        assert_eq!(x, 1920 - 52 - 8, "8 px da borda direita");
        assert_eq!(y, (1040 - 220) / 2, "centralizada na vertical");
    }

    #[test]
    fn na_direita_a_area_de_hover_vai_ate_a_borda() {
        let (x, y, w, h) = layout(RIGHT, FULL_HD, VERTICAL_PILL, 1.0);
        let zone = hover_zone(Anchor::Right, FULL_HD, x, y, w, h);
        assert!(
            zone.contains((1919, 520)),
            "encostar na borda direita mostra"
        );
        assert!(zone.contains((x, y)), "canto da barra");
        assert!(!zone.contains((x - 1, 520)), "à esquerda da barra");
        assert!(!zone.contains((1919, y - 1)), "acima da barra");
        assert!(!zone.contains((1919, y + 220)), "abaixo da barra");
    }

    #[test]
    fn posicao_le_os_valores_da_configuracao() {
        for anchor in [Anchor::Top, Anchor::Right, Anchor::Bottom, Anchor::Left] {
            assert_eq!(Anchor::parse(anchor.as_str()), Some(anchor));
        }
        assert_eq!(Anchor::parse("center"), None);
        assert_eq!(parse_offset("0.25"), Some(0.25));
        assert_eq!(parse_offset("1.5"), None);
        assert_eq!(parse_offset("meio"), None);
        assert_eq!(parse_hover_delay("300"), Some(Duration::from_millis(300)));
        assert_eq!(parse_hover_delay("5000"), None);
    }

    #[test]
    fn no_topo_segue_o_ponto_da_borda() {
        let at = Placement {
            anchor: Anchor::Top,
            offset: 0.8,
        };
        let (x, y, _, _) = layout(at, FULL_HD, PILL_SIZE, 1.0);
        assert_eq!(x, 1536 - 210, "centro em 80% da largura");
        assert_eq!(y, 8);
    }

    #[test]
    fn perto_do_canto_nao_sai_da_tela() {
        let at = Placement {
            anchor: Anchor::Top,
            offset: 1.0,
        };
        let (x, _, w, _) = layout(at, FULL_HD, PILL_SIZE, 1.0);
        assert_eq!(x + w as i32, 1920 - 8, "encosta no canto com a margem");
        let at = Placement {
            anchor: Anchor::Left,
            offset: 0.0,
        };
        let (x, y, _, _) = layout(at, FULL_HD, VERTICAL_PILL, 1.0);
        assert_eq!((x, y), (8, 8));
    }

    #[test]
    fn na_base_fica_acima_da_barra_de_tarefas() {
        let at = Placement {
            anchor: Anchor::Bottom,
            offset: 0.5,
        };
        let (x, y, w, h) = layout(at, FULL_HD, PILL_SIZE, 1.0);
        assert_eq!(y, 1040 - 44 - 8);
        let zone = hover_zone(Anchor::Bottom, FULL_HD, x, y, w, h);
        assert!(
            zone.contains((960, 1039)),
            "encostar na base da área mostra"
        );
        assert!(!zone.contains((960, y - 1)), "acima da barra");
    }

    #[test]
    fn na_esquerda_a_area_de_hover_vai_ate_a_borda() {
        let at = Placement {
            anchor: Anchor::Left,
            offset: 0.5,
        };
        let (x, y, w, h) = layout(at, FULL_HD, VERTICAL_PILL, 1.0);
        let zone = hover_zone(Anchor::Left, FULL_HD, x, y, w, h);
        assert!(zone.contains((0, 520)));
        assert!(!zone.contains((x + 52, 520)), "à direita da barra");
    }

    #[test]
    fn soltar_perto_da_borda_direita_encaixa_nela() {
        // Barra horizontal solta a 30 px da direita, na altura de 25%.
        let p = snap(FULL_HD, rect(1920 - 420 - 30, 240, 420, 44));
        assert_eq!(p.anchor, Anchor::Right);
        assert!((p.offset - 262.0 / 1040.0).abs() < 1e-9);
    }

    #[test]
    fn soltar_perto_do_topo_guarda_o_ponto_horizontal() {
        let p = snap(FULL_HD, rect(100, 20, 420, 44));
        assert_eq!(p.anchor, Anchor::Top);
        assert!((p.offset - 310.0 / 1920.0).abs() < 1e-9);
    }

    #[test]
    fn soltar_fora_da_tela_fica_no_limite() {
        let p = snap(FULL_HD, rect(-300, 500, 52, 220));
        assert_eq!(p.anchor, Anchor::Left);
        let p = snap(FULL_HD, rect(-500, -80, 420, 44));
        assert_eq!(p.offset, 0.0);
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
