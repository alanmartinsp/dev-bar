//! Diagnóstico: erros da interface aparecem no log do núcleo (terminal do
//! `tauri dev`), já que as janelas não têm console visível.

/// Registra uma mensagem enviada pela interface.
#[tauri::command]
pub fn frontend_log(window: tauri::Window, level: String, message: String) {
    eprintln!("[dev-bar:{}] {level}: {message}", window.label());
}
