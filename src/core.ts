import { invoke } from "@tauri-apps/api/core";

/** Modo da ilha controlado pelo núcleo (evento `island-mode`). */
export type Mode = "pill" | "switcher";

export const MODE_EVENT = "island-mode";

export type IslandStatus = {
  mode: Mode;
  shortcut_error: string | null;
};

export const islandStatus = () => invoke<IslandStatus>("island_status");

/** Fecha o trocador e devolve o foco à janela que estava ativa antes. */
export const closeSwitcher = () => invoke<void>("close_switcher");
