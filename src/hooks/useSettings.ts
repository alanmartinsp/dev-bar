import { useCallback, useEffect, useState } from "react";
import { api, onEvent, SETTINGS_CHANGED } from "../api";

/** Padrões usados enquanto as configurações não chegam do núcleo. */
export const DEFAULT_SETTINGS: Record<string, string> = {
  "shortcut.open_switcher": "Ctrl+Alt+J",
  "shortcut.toggle_pill": "Ctrl+Alt+H",
  "fetch.cron": "0 */2 * * *",
  "fetch.max_parallel": "4",
  "terminal.default": "windows-terminal",
  "island.position": "top",
  "pill.hidden": "false",
};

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
