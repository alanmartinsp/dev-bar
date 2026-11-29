import { invoke } from "@tauri-apps/api/core";
import type { Project, StoredStatus } from "./api";

/** Modo da barra controlado pelo núcleo (evento `island-mode`). */
export type Mode = "pill" | "switcher" | "switching" | "notification";

export const MODE_EVENT = "island-mode";

export type IslandStatus = {
  mode: Mode;
  shortcut_error: string | null;
};

export const islandStatus = () => invoke<IslandStatus>("island_status");

/** Pede ao núcleo para mudar o modo da barra. */
export const setIslandMode = (mode: Mode, restoreFocus = false) =>
  invoke<void>("set_island_mode", { mode, restoreFocus });

/** Começa a arrastar a barra; ao soltar, o núcleo a encaixa na borda mais próxima. */
export const startIslandDrag = () => invoke<void>("start_island_drag");

/** Fecha a barra (`Esc`) e devolve o foco à janela que estava ativa antes. */
export const closeSwitcher = () => invoke<void>("close_switcher");

export type SwitcherData = {
  current_id: number | null;
  /** Até 4 repos usados por último (teclas `1–4`), sem o atual. */
  recent_ids: number[];
  projects: Project[];
};

/** Dados do trocador, lidos da memória do núcleo (sem esperar git). */
export const switcherData = () => invoke<SwitcherData>("switcher_data");

export const SWITCHED = "switched";

/** O que o dev-bar fez numa troca de projeto (estado "Trocando"). */
export type SwitchReport = {
  repo_id: number;
  name: string;
  from: string | null;
  /** Nome do editor configurado (VS Code, VS Code Insiders...). */
  editor_label: string;
  editor: "focused" | "opened" | null;
  /** O terminal só abre na troca quando o repo tem "Comandos ao abrir". */
  terminal_requested: boolean;
  /** Nome da janela do Windows Terminal, se abriu. */
  terminal: string | null;
  status: StoredStatus | null;
  default_branch: string;
  errors: string[];
  elapsed_ms: number;
};

/** Troca para o repo: editor na frente (e terminal, se houver comandos). */
export const switchRepo = (id: number) => invoke<SwitchReport>("switch_repo", { id });

export const openEditor = (path: string) => invoke<"focused" | "opened">("open_editor", { path });
export const openTerminal = (path: string) => invoke<void>("open_terminal", { path });
export const openExplorer = (path: string) => invoke<void>("open_explorer", { path });
