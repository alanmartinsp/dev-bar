import { useCallback, useEffect, useState } from "react";
import { api, onEvent, SETTINGS_CHANGED } from "../api";

/** Padrões usados enquanto as configurações não chegam do núcleo. */
export const DEFAULT_SETTINGS: Record<string, string> = {
  "shortcut.open_switcher": "Ctrl+Alt+J",
  "shortcut.toggle_pill": "Ctrl+Alt+H",
  "shortcut.show_pill": "Ctrl+Alt+K",
  "fetch.cron": "0 */2 * * *",
  "fetch.max_parallel": "4",
  "terminal.default": "windows-terminal",
  "editor.default": "vscode",
  "editor.custom_path": "",
  "island.position": "top",
  "island.offset": "0.5",
  "island.hover_delay": "300",
  "pill.hidden": "false",
  "update.auto": "true",
};

const EDITOR_LABELS: Record<string, string> = {
  vscode: "VS Code",
  "vscode-insiders": "VS Code Insiders",
  cursor: "Cursor",
  windsurf: "Windsurf",
};

/** Nome do editor configurado, para os rótulos das ações. */
export function editorLabel(settings: Record<string, string>): string {
  const id = settings["editor.default"] ?? "vscode";
  if (id !== "custom") return EDITOR_LABELS[id] ?? "VS Code";
  const file = (settings["editor.custom_path"] ?? "").split(/[\\/]/).pop() ?? "";
  return file.replace(/\.(exe|cmd|bat)$/i, "") || "editor";
}

/** Configurações (`settings`), atualizadas a cada `settings-changed`. */
export function useSettings() {
  const [settings, setSettings] = useState<Record<string, string>>(DEFAULT_SETTINGS);

  const reload = useCallback(() => {
    api
      .getSettings()
      .then((s) => setSettings({ ...DEFAULT_SETTINGS, ...s }))
      .catch((e) => console.error("get_settings falhou", e));
  }, []);

  useEffect(() => {
    reload();
    return onEvent(SETTINGS_CHANGED, reload);
  }, [reload]);

  return { settings, reload };
}
