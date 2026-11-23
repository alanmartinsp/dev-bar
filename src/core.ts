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

export type DevRepo = { name: string; path: string };
export type DevRepos = { file: string; repos: DevRepo[] };

/** Lista provisória de repos (T07), lida de `dev-repos.txt`. */
export const devRepos = () => invoke<DevRepos>("dev_repos");

export type SwitchReport = {
  name: string;
  vscode: "focused" | "opened" | null;
  errors: string[];
  elapsed_ms: number;
};

/** Troca para o repo: terminal na pasta e VS Code na frente. */
export const switchTo = (path: string) => invoke<SwitchReport>("switch_to", { path });
