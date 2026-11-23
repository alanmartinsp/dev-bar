//! Núcleo do dev-bar.
//!
//! A interface (React no WebView2) só desenha; todo o trabalho real acontece
//! aqui, exposto por comandos IPC e devolvido por eventos.

mod db;
mod git;
mod switcher;
mod window;

use serde::Serialize;
use tauri::{AppHandle, Emitter};

/// Payload do evento de exemplo `pong`.
#[derive(Clone, Serialize)]
struct PongEvent {
    message: String,
}

/// Comando de exemplo: responde à interface e emite um evento de volta.
#[tauri::command]
fn ping(app: AppHandle) -> Result<String, String> {
    app.emit(
        "pong",
        PongEvent {
            message: "evento emitido pelo núcleo".into(),
        },
    )
    .map_err(|e| e.to_string())?;
    Ok("pong".into())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![ping])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o dev-bar");
}
