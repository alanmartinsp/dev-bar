//! Atalhos globais configuráveis (T28): lidos de `settings`, registrados na
//! inicialização e trocados em tempo de execução pela tela de configurações.

use std::collections::HashMap;
use std::str::FromStr;
use std::sync::Mutex;

use serde::Deserialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use crate::db::{commands::SETTINGS_CHANGED, store, Db};
use crate::window;

/// Ações com atalho global.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    OpenSwitcher,
    TogglePill,
    /// Mostra a pílula como se o cursor estivesse sobre a área dela.
    ShowPill,
}

impl Action {
    pub const ALL: [Action; 3] = [Action::OpenSwitcher, Action::TogglePill, Action::ShowPill];

    fn setting_key(self) -> &'static str {
        match self {
            Action::OpenSwitcher => "shortcut.open_switcher",
            Action::TogglePill => "shortcut.toggle_pill",
            Action::ShowPill => "shortcut.show_pill",
        }
    }

    fn default_accel(self) -> &'static str {
        match self {
            Action::OpenSwitcher => "Ctrl+Alt+J",
            Action::TogglePill => "Ctrl+Alt+H",
            Action::ShowPill => "Ctrl+Alt+K",
        }
    }

    fn run(self, app: &AppHandle) {
        match self {
            Action::OpenSwitcher => window::open_switcher(app),
            Action::TogglePill => window::toggle_pill(app),
            Action::ShowPill => window::peek_pill(app),
        }
    }
}

/// Atalhos registrados agora, por ação.
#[derive(Default)]
pub struct Shortcuts(Mutex<HashMap<Action, Shortcut>>);

/// Plugin de atalho global: cada atalho registrado dispara a sua ação.
pub fn plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| {
            if event.state() != ShortcutState::Pressed {
                return;
            }
            let action = app
                .state::<Shortcuts>()
                .0
                .lock()
                .unwrap()
                .iter()
                .find(|(_, s)| s.id() == shortcut.id())
                .map(|(a, _)| *a);
            if let Some(action) = action {
                action.run(app);
            }
        })
        .build()
}

/// Valida um atalho como `Ctrl+Alt+J`. Exige um modificador, exceto teclas F.
pub fn parse(accel: &str) -> Result<Shortcut, String> {
    let shortcut = Shortcut::from_str(accel.trim())
        .map_err(|e| format!("atalho inválido \"{accel}\": {e}"))?;
    let has_modifier = !shortcut.mods.is_empty();
    let is_function_key = format!("{:?}", shortcut.key).starts_with('F');
    if !has_modifier && !is_function_key {
        return Err("use pelo menos uma tecla modificadora (Ctrl, Alt, Shift ou Win)".into());
    }
    Ok(shortcut)
}

fn accel_for(app: &AppHandle, action: Action) -> String {
    app.state::<Db>()
        .with(|c| store::get_setting(c, action.setting_key()))
        .ok()
        .flatten()
        .unwrap_or_else(|| action.default_accel().to_string())
}

/// Registra os atalhos salvos. Falha ao registrar o do trocador aparece na pílula.
pub fn setup(app: &AppHandle) {
    app.manage(Shortcuts::default());
    for action in Action::ALL {
        let accel = accel_for(app, action);
        let result = parse(&accel).and_then(|s| {
            app.global_shortcut()
                .register(s)
                .map(|_| s)
                .map_err(|e| e.to_string())
        });
        match result {
            Ok(shortcut) => {
                app.state::<Shortcuts>()
                    .0
                    .lock()
                    .unwrap()
                    .insert(action, shortcut);
            }
            Err(e) => {
                let message = format!("{accel} indisponível: {e}");
                log::error!("{message}");
                if action == Action::OpenSwitcher {
                    window::set_shortcut_error(app, Some(message));
                }
            }
        }
    }
}

/// Troca o atalho de uma ação. Se o novo não puder ser registrado (já usado
/// por outro app), o anterior continua valendo.
pub fn change(app: &AppHandle, action: Action, accel: &str) -> Result<(), String> {
    let new = parse(accel)?;
    let state = app.state::<Shortcuts>();
    let old = state.0.lock().unwrap().get(&action).copied();
    if old.map(|o| o.id()) == Some(new.id()) {
        return Ok(());
    }
    let taken_by_other = state
        .0
        .lock()
        .unwrap()
        .iter()
        .any(|(a, s)| *a != action && s.id() == new.id());
    if taken_by_other {
        return Err("esse atalho já é usado por outra ação do dev-bar".into());
    }
    app.global_shortcut()
        .register(new)
        .map_err(|e| format!("{accel} indisponível (outro app já usa?): {e}"))?;
    if let Some(old) = old {
        let _ = app.global_shortcut().unregister(old);
    }
    state.0.lock().unwrap().insert(action, new);
    app.state::<Db>()
        .with(|c| store::set_setting(c, action.setting_key(), accel.trim()))
        .map_err(|e| e.to_string())?;
    if action == Action::OpenSwitcher {
        window::set_shortcut_error(app, None);
    }
    let _ = app.emit(SETTINGS_CHANGED, action.setting_key());
    Ok(())
}

#[tauri::command]
pub fn set_shortcut(app: AppHandle, action: Action, accel: String) -> Result<(), String> {
    change(&app, action, &accel)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aceita_atalhos_com_modificador() {
        assert!(parse("Ctrl+Alt+J").is_ok());
        assert!(parse("ctrl+shift+space").is_ok());
        assert!(parse("Alt+1").is_ok());
        assert!(parse("F8").is_ok(), "tecla F sozinha é permitida");
    }

    #[test]
    fn recusa_atalhos_invalidos() {
        assert!(parse("J").is_err(), "sem modificador");
        assert!(parse("Ctrl+Alt+NaoExiste").is_err());
        assert!(parse("").is_err());
    }

    #[test]
    fn mesmo_texto_mesmo_atalho() {
        assert_eq!(
            parse("Ctrl+Alt+J").unwrap().id(),
            parse("ctrl+alt+j").unwrap().id()
        );
    }
}
