import { invoke } from "@tauri-apps/api/core";
import type { Project } from "./api";

/** Modo da ilha controlado pelo núcleo (evento `island-mode`). */
export type Mode = "pill" | "expanded" | "switcher" | "switching" | "notification";

export const MODE_EVENT = "island-mode";

export type IslandStatus = {
  mode: Mode;
  shortcut_error: string | null;
};

export const islandStatus = () => invoke<IslandStatus>("island_status");

/** Pede ao núcleo para mudar o modo da ilha. */
export const setIslandMode = (mode: Mode, restoreFocus = false) =>
  invoke<void>("set_island_mode", { mode, restoreFocus });

/** Fecha a ilha (`Esc`) e devolve o foco à janela que estava ativa antes. */
export const closeSwitcher = () => invoke<void>("close_switcher");

export type SwitcherData = {
  current_id: number | null;
  /** Até 4 repos usados por último (teclas `1–4`), sem o atual. */
  recent_ids: number[];
  projects: Project[];
};

/** Dados do trocador, lidos da memória do núcleo (sem esperar git). */
export const switcherData = () => invoke<SwitcherData>("switcher_data");

export type SwitchReport = {
  repo_id: number;
  name: string;
  vscode: "focused" | "opened" | null;
  terminal: boolean;
  errors: string[];
  elapsed_ms: number;
};

/** Troca para o repo: terminal na pasta e VS Code na frente. */
export const switchRepo = (id: number) => invoke<SwitchReport>("switch_repo", { id });

export const openVscode = (path: string) => invoke<"focused" | "opened">("open_vscode", { path });
export const openTerminal = (path: string) => invoke<void>("open_terminal", { path });
