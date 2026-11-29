//! Atualização automática pelas releases do GitHub.
//!
//! Procura uma versão nova ao abrir e uma vez por dia, baixa em segundo plano
//! e confere a assinatura. Nada reinicia sozinho: a troca só acontece quando a
//! pessoa pede. Falhas da procura automática vão só para o log.

use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use semver::Version;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::actions::SyncState;
use crate::db::{store, Db};

/// Evento com o `UpdateStatus` atual.
pub const UPDATE_STATUS: &str = "update-status";

/// Configuração: procurar atualizações sozinho (`true` ou `false`).
pub const AUTO_KEY: &str = "update.auto";

/// Espera depois de abrir, para não disputar com o início do app.
const FIRST_CHECK: Duration = Duration::from_secs(15);
const INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);
/// De quanto em quanto tempo o relógio é conferido. Usa a hora do sistema
/// porque o computador pode ter ficado suspenso.
const TICK: Duration = Duration::from_secs(10 * 60);
const TIMEOUT: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    #[default]
    Idle,
    Checking,
    Downloading,
    UpToDate,
    Ready,
    Error,
    /// Rodando do código: não há instalação para atualizar.
    Unsupported,
}

/// O que mudou numa versão.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VersionNotes {
    pub version: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct UpdateStatus {
    pub phase: Phase,
    pub current: String,
    /// Versão nova, quando há uma baixando ou pronta.
    pub version: Option<String>,
    /// Notas das versões depois da instalada, da mais nova para a mais antiga.
    pub notes: Vec<VersionNotes>,
    pub error: Option<String>,
}

struct Ready {
    update: Update,
    bytes: Vec<u8>,
}

#[derive(Default)]
pub struct UpdateState {
    status: Mutex<UpdateStatus>,
    ready: Mutex<Option<Ready>>,
}

/// Inicia a procura automática.
pub fn setup(app: &AppHandle) {
    let state = UpdateState::default();
    {
        let mut status = state.status.lock().unwrap();
        status.current = app.package_info().version.to_string();
        if cfg!(debug_assertions) {
            status.phase = Phase::Unsupported;
        }
    }
    app.manage(state);
    if cfg!(debug_assertions) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(FIRST_CHECK);
        let mut last: Option<SystemTime> = None;
        loop {
            if is_due(last, SystemTime::now()) && auto_enabled(&app) {
                last = Some(SystemTime::now());
                tauri::async_runtime::block_on(check(&app, false));
            }
            std::thread::sleep(TICK);
        }
    });
}

/// Já passou um dia desde a última procura? Relógio atrasado conta como sim.
fn is_due(last: Option<SystemTime>, now: SystemTime) -> bool {
    last.is_none_or(|t| now.duration_since(t).map_or(true, |d| d >= INTERVAL))
}

fn auto_enabled(app: &AppHandle) -> bool {
    app.state::<Db>()
        .with(|c| store::get_setting(c, AUTO_KEY))
        .ok()
        .flatten()
        .is_none_or(|v| v != "false")
}

fn set_status(app: &AppHandle, change: impl FnOnce(&mut UpdateStatus)) -> UpdateStatus {
    let status = {
        let state = app.state::<UpdateState>();
        let mut status = state.status.lock().unwrap();
        change(&mut status);
        status.clone()
    };
    if let Err(e) = app.emit(UPDATE_STATUS, &status) {
        log::error!("falha ao emitir {UPDATE_STATUS}: {e}");
    }
    status
}

/// Procura e baixa. Uma procura por vez; com uma versão já pronta, não faz
/// nada. `manual` mostra o erro na tela; a automática só o registra.
async fn check(app: &AppHandle, manual: bool) -> UpdateStatus {
    {
        let state = app.state::<UpdateState>();
        let mut status = state.status.lock().unwrap();
        if matches!(
            status.phase,
            Phase::Checking | Phase::Downloading | Phase::Ready | Phase::Unsupported
        ) {
            return status.clone();
        }
        status.phase = Phase::Checking;
        status.error = None;
    }
    set_status(app, |_| {});

    match find_and_download(app).await {
        Ok(Some(ready)) => {
            let version = ready.update.version.clone();
            *app.state::<UpdateState>().ready.lock().unwrap() = Some(ready);
            set_status(app, |s| {
                s.phase = Phase::Ready;
                s.version = Some(version);
            })
        }
        Ok(None) => set_status(app, |s| {
            s.phase = Phase::UpToDate;
            s.version = None;
        }),
        Err(e) => {
            eprintln!("[dev-bar] procura de atualização falhou: {e}");
            set_status(app, |s| {
                s.version = None;
                s.notes.clear();
                if manual {
                    s.phase = Phase::Error;
                    s.error = Some(e);
                } else {
                    s.phase = Phase::Idle;
                }
            })
        }
    }
}

async fn find_and_download(app: &AppHandle) -> Result<Option<Ready>, String> {
    let updater = app
        .updater_builder()
        .timeout(TIMEOUT)
        .build()
        .map_err(|e| e.to_string())?;
    let Some(update) = updater.check().await.map_err(|e| e.to_string())? else {
        return Ok(None);
    };
    let notes = select_notes(
        update.body.as_deref().unwrap_or_default(),
        &update.current_version,
        &update.version,
    );
    set_status(app, |s| {
        s.phase = Phase::Downloading;
        s.version = Some(update.version.clone());
        s.notes = notes;
    });
    // `download` confere a assinatura e recusa um arquivo adulterado.
    let bytes = update
        .download(|_, _| {}, || {})
        .await
        .map_err(|e| e.to_string())?;
    Ok(Some(Ready { update, bytes }))
}

/// Notas das versões depois de `current` até `latest`, da mais nova para a
/// mais antiga. O texto tem uma seção `## <versão>` para cada uma.
fn select_notes(text: &str, current: &str, latest: &str) -> Vec<VersionNotes> {
    let (Ok(current), Ok(latest)) = (Version::parse(current), Version::parse(latest)) else {
        return Vec::new();
    };
    let mut found: Vec<(Version, String)> = Vec::new();
    let mut section: Option<(Version, String)> = None;
    for line in text.lines() {
        let heading = line
            .strip_prefix("## ")
            .and_then(|v| Version::parse(v.trim().trim_start_matches('v')).ok());
        if let Some(version) = heading {
            found.extend(section.replace((version, String::new())));
        } else if let Some((_, body)) = section.as_mut() {
            body.push_str(line);
            body.push('\n');
        }
    }
    found.extend(section);
    found.retain(|(v, body)| *v > current && *v <= latest && !body.trim().is_empty());
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.dedup_by(|a, b| a.0 == b.0);
    found
        .into_iter()
        .map(|(version, body)| VersionNotes {
            version: version.to_string(),
            text: body.trim().to_string(),
        })
        .collect()
}

#[tauri::command]
pub fn update_status(state: tauri::State<'_, UpdateState>) -> UpdateStatus {
    state.status.lock().unwrap().clone()
}

/// "Procurar atualizações", em Configurações.
#[tauri::command]
pub async fn check_updates(app: AppHandle) -> UpdateStatus {
    check(&app, true).await
}

/// "Reiniciar e atualizar": fecha o app, instala e abre a versão nova.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    if app.state::<SyncState>().is_running() {
        return Err("há uma sincronização em andamento; espere ela terminar".into());
    }
    let state = app.state::<UpdateState>();
    let ready = state.ready.lock().unwrap();
    let ready = ready.as_ref().ok_or("nenhuma atualização pronta")?;
    // No Windows, `install` só volta se falhar: o processo termina nele.
    ready
        .update
        .install(&ready.bytes)
        .map_err(|e| format!("não foi possível instalar: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn versions(notes: &[VersionNotes]) -> Vec<&str> {
        notes.iter().map(|n| n.version.as_str()).collect()
    }

    const NOTES: &str =
        "## 0.9.0\n- nove\n\n## 0.11.0\n- onze\n- mais\n## 0.10.0\n\n## 0.8.0\n- oito";

    #[test]
    fn so_a_versao_nova() {
        let notes = select_notes(NOTES, "0.10.0", "0.11.0");
        assert_eq!(versions(&notes), ["0.11.0"]);
        assert_eq!(notes[0].text, "- onze\n- mais");
    }

    #[test]
    fn versoes_puladas_da_mais_nova_para_a_mais_antiga_sem_vazias() {
        // 0.10.0 está sem notas e 0.8.0 é a instalada.
        let notes = select_notes(NOTES, "0.8.0", "0.11.0");
        assert_eq!(versions(&notes), ["0.11.0", "0.9.0"]);
    }

    #[test]
    fn ignora_notas_acima_da_versao_oferecida_e_repetidas() {
        let text = "## 0.3.0\n- c\n## 0.2.0\n- b\n## v0.2.0\n- outra";
        let notes = select_notes(text, "0.1.0", "0.2.0");
        assert_eq!(versions(&notes), ["0.2.0"]);
        assert_eq!(notes[0].text, "- b");
    }

    #[test]
    fn sem_notas_ou_sem_secao_fica_vazio() {
        assert!(select_notes("", "0.1.0", "0.2.0").is_empty());
        assert!(select_notes("texto solto", "0.1.0", "0.2.0").is_empty());
        assert!(select_notes(NOTES, "não é versão", "0.2.0").is_empty());
    }

    #[test]
    fn subtitulos_fazem_parte_da_secao() {
        let notes = select_notes("## 0.2.0\n### Novo\n- x", "0.1.0", "0.2.0");
        assert_eq!(notes[0].text, "### Novo\n- x");
    }

    #[test]
    fn procura_uma_vez_por_dia() {
        let now = SystemTime::now();
        assert!(is_due(None, now));
        assert!(!is_due(Some(now - Duration::from_secs(3600)), now));
        assert!(is_due(Some(now - INTERVAL), now));
        assert!(is_due(Some(now + Duration::from_secs(60)), now));
    }
}
