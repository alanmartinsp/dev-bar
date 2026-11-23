import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

/** Repositório cadastrado (tabela `repos`). */
export type Repo = {
  id: number;
  name: string;
  path: string;
  remote_url: string | null;
  group_id: number | null;
  default_branch: string;
  pinned: boolean;
  created_at: string;
  /** A pasta deixou de existir no disco. */
  missing: boolean;
};

/** Dados editáveis de um repositório. */
export type RepoInput = Omit<Repo, "id" | "created_at" | "missing">;

export type Group = { id: number; name: string; sort_order: number };

/** Resultado da validação de uma pasta no cadastro. */
export type FolderInfo = {
  path: string;
  name: string;
  remote_url: string | null;
  default_branch: string | null;
  remote_branches: string[];
};

export const REPOS_CHANGED = "repos-changed";
export const SETTINGS_CHANGED = "settings-changed";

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
