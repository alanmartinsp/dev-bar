import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

/** Repositório cadastrado (tabela `repos`). */
export type Repo = {
  id: number;
  name: string;
  path: string;
  remote_url: string | null;
  /** Link da página definido pelo usuário; `null` usa o derivado do remoto. */
  page_url: string | null;
  /** Link da página derivado do remoto. */
  default_page_url: string | null;
  group_id: number | null;
  default_branch: string;
  pinned: boolean;
  created_at: string;
  /** A pasta deixou de existir no disco. */
  missing: boolean;
};

/** Dados editáveis de um repositório. */
export type RepoInput = Omit<Repo, "id" | "created_at" | "missing" | "default_page_url">;

export type Group = { id: number; name: string; sort_order: number };

/** Resultado da validação de uma pasta no cadastro. */
export type FolderInfo = {
  path: string;
  name: string;
  remote_url: string | null;
  default_page_url: string | null;
  default_branch: string | null;
  remote_branches: string[];
};

/** Os 5 status do PRD, na ordem de prioridade. */
export type RepoState = "conflito" | "rebase" | "alterado" | "atras" | "em_dia";

/** Último status conhecido de um repo (`repo_status`). */
export type StoredStatus = {
  repo_id: number;
  branch: string | null;
  behind: number;
  dirty_files: number;
  state: RepoState;
  last_commit: { sha: string; message: string; at: string } | null;
  error: string | null;
  fetched_at: string | null;
};

/** Repo com grupo e último status: o projeto atual ou um item do trocador. */
export type Project = { repo: Repo; group: string | null; status: StoredStatus | null };

/** Resultado de um repo no "Sincronizar todos". */
export type SyncOutcome =
  | { kind: "updated"; commits: number }
  | { kind: "up_to_date" }
  | { kind: "needs_you"; reason: string }
  | { kind: "error"; message: string };

export type SyncSummary = {
  updated: number;
  up_to_date: number;
  needs_you: number;
  errors: number;
  items: { repo_id: number; name: string; outcome: SyncOutcome }[];
};

export type UpdatePhase =
  "idle" | "checking" | "downloading" | "up_to_date" | "ready" | "error" | "unsupported";

export type UpdateStatus = {
  phase: UpdatePhase;
  /** Versão instalada. */
  current: string;
  version: string | null;
  /** O que mudou desde a instalada, da mais nova para a mais antiga. */
  notes: { version: string; text: string }[];
  error: string | null;
};

export type SyncProgress = { done: number; total: number };

/** Editor ou terminal conhecido; `path` é `null` quando não está instalado. */
export type AppChoice = { id: string; label: string; path: string | null };

export type AppsInfo = {
  editors: AppChoice[];
  terminals: AppChoice[];
  /** Todos os shells abrem dentro do Windows Terminal. */
  windows_terminal: boolean;
};

export const UPDATE_STATUS = "update-status";
export const SYNC_PROGRESS = "sync-progress";
export const SYNC_DONE = "sync-done";
export const STATUS_CHANGED = "repo-status-changed";
export const CURRENT_CHANGED = "current-changed";
export const REPOS_CHANGED = "repos-changed";
export const SETTINGS_CHANGED = "settings-changed";
export const SHORTCUT_ERROR = "shortcut-error";

export const api = {
  listRepos: () => invoke<Repo[]>("list_repos"),
  createRepo: (input: RepoInput) => invoke<Repo>("create_repo", { input }),
  updateRepo: (id: number, input: RepoInput) => invoke<Repo>("update_repo", { id, input }),
  setPinned: (id: number, pinned: boolean) => invoke<void>("set_pinned", { id, pinned }),
  deleteRepo: (id: number) => invoke<void>("delete_repo", { id }),
  listGroups: () => invoke<Group[]>("list_groups"),
  createGroup: (name: string) => invoke<Group>("create_group", { name }),
  renameGroup: (id: number, name: string) => invoke<void>("rename_group", { id, name }),
  deleteGroup: (id: number) => invoke<void>("delete_group", { id }),
  getSettings: () => invoke<Record<string, string>>("get_settings"),
  setSetting: (key: string, value: string) => invoke<void>("set_setting", { key, value }),
  openManager: (tab?: "repos" | "settings" | "add") => invoke<void>("open_manager", { tab }),
  pickFolder: () => invoke<string | null>("pick_folder"),
  inspectFolder: (path: string) => invoke<FolderInfo>("inspect_folder", { path }),
  currentProject: () => invoke<Project | null>("current_project"),
  listStatuses: () => invoke<StoredStatus[]>("list_statuses"),
  refreshRepo: (id: number, fetch: boolean) => invoke<StoredStatus>("refresh_repo", { id, fetch }),
  previewCron: (expr: string) => invoke<string[]>("preview_cron", { expr }),
  pullRepo: (id: number) => invoke<{ commits: number; status: StoredStatus }>("pull_repo", { id }),
  syncRepo: (id: number) => invoke<SyncOutcome>("sync_repo", { id }),
  syncAll: () => invoke<SyncSummary>("sync_all"),
  openRepoPage: (id: number) => invoke<string>("open_repo_page", { id }),
  setShortcut: (action: "open_switcher" | "toggle_pill" | "show_pill", accel: string) =>
    invoke<void>("set_shortcut", { action, accel }),
  getRepoCommands: (id: number) => invoke<string[]>("get_repo_commands", { id }),
  setRepoCommands: (id: number, commands: string[]) =>
    invoke<void>("set_repo_commands", { id, commands }),
  listApps: () => invoke<AppsInfo>("list_apps"),
  pickProgram: () => invoke<string | null>("pick_program"),
  updateStatus: () => invoke<UpdateStatus>("update_status"),
  checkUpdates: () => invoke<UpdateStatus>("check_updates"),
  /** Fecha o app, instala e abre a versão nova; só volta se falhar. */
  installUpdate: () => invoke<void>("install_update"),
  getAutostart: () => invoke<boolean>("get_autostart"),
  setAutostart: (enabled: boolean) => invoke<void>("set_autostart", { enabled }),
};

/** Escuta um evento do núcleo e devolve a função para parar de escutar. */
export function onEvent<T>(name: string, handler: (payload: T) => void): () => void {
  const unlisten: Promise<UnlistenFn> = listen<T>(name, (e) => handler(e.payload));
  return () => {
    unlisten.then((fn) => fn());
  };
}

/** Mensagem legível de um erro vindo do núcleo. */
export const errorText = (err: unknown) => (typeof err === "string" ? err : String(err));
