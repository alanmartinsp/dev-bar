import React, { Suspense, lazy } from "react";
import ReactDOM from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";

/** Envia erros da interface para o log do núcleo (terminal do `tauri dev`). */
const report = (message: string) =>
  invoke("frontend_log", { level: "error", message }).catch(() => {});
window.addEventListener("error", (e) => report(`${e.message} @ ${e.filename}:${e.lineno}`));
window.addEventListener("unhandledrejection", (e) => report(`promise: ${String(e.reason)}`));

/**
 * O mesmo bundle serve as duas janelas. Cada tela é carregada sob demanda,
 * para que o CSS transparente da ilha não vaze para a janela de cadastro.
 */
const view = new URLSearchParams(window.location.search).get("view");
const Root =
  view === "manager" ? lazy(() => import("./manager/ManagerApp")) : lazy(() => import("./App"));

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <Suspense fallback={null}>
      <Root />
    </Suspense>
  </React.StrictMode>,
);
