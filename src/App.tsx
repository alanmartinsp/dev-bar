import { useEffect, useRef, useState } from "react";
import { api, onEvent, SHORTCUT_ERROR, SYNC_DONE, type SyncSummary } from "./api";
import { useSettings } from "./hooks/useSettings";
import { displayShortcut } from "./shortcutText";
import { HealthPill } from "./components/HealthPill";
import { parseAnchor } from "./anchor";
import { Switcher } from "./components/Switcher";
import { Switching } from "./components/Switching";
import { Notification } from "./components/Notification";
import { useIslandSize } from "./hooks/useIslandSize";
import { useHealth } from "./hooks/useHealth";
import { useUpdate } from "./hooks/useUpdate";
import { useSyncProgress } from "./hooks/useSyncProgress";
import type { HealthCategory } from "./health";
import {
  closeSwitcher,
  islandStatus,
  MODE_EVENT,
  setIslandMode,
  SWITCHED,
  type Mode,
  type SwitchReport,
} from "./core";
import "./App.css";

function App() {
  const islandRef = useRef<HTMLDivElement>(null);
  const [mode, setMode] = useState<Mode>("pill");
  const [shortcutError, setShortcutError] = useState<string | null>(null);
  const [lastSwitch, setLastSwitch] = useState<SwitchReport | null>(null);
  const [lastSync, setLastSync] = useState<SyncSummary | null>(null);
  /** Filtro com que o trocador abre (clique num número da barra). */
  const [switcherFilter, setSwitcherFilter] = useState<HealthCategory | null>(null);
  const health = useHealth();
  const sync = useSyncProgress();
  const update = useUpdate();
  const { settings } = useSettings();
  const switcherKey = displayShortcut(settings["shortcut.open_switcher"]);
  const anchor = parseAnchor(settings["island.position"]);
  useIslandSize(islandRef);

  useEffect(() => {
    const offMode = onEvent<Mode>(MODE_EVENT, (next) => {
      // O filtro só vale para a abertura pelo clique; o atalho abre sem filtro.
      if (next !== "switcher") setSwitcherFilter(null);
      setMode(next);
    });
    const offSwitch = onEvent<SwitchReport>(SWITCHED, setLastSwitch);
    const offSync = onEvent<SyncSummary>(SYNC_DONE, setLastSync);
    const offShortcut = onEvent<string | null>(SHORTCUT_ERROR, setShortcutError);
    islandStatus()
      .then((s) => {
        setMode(s.mode);
        setShortcutError(s.shortcut_error);
      })
      .catch((err) => console.error("island_status falhou", err));
    return () => {
      offMode();
      offSwitch();
      offSync();
      offShortcut();
    };
  }, []);

  let content;
  if (mode === "switcher") {
    content = (
      <Switcher
        initialFilter={switcherFilter}
        onClose={() => closeSwitcher()}
        onSwitched={setLastSwitch}
      />
    );
  } else if (mode === "switching" && lastSwitch) {
    content = <Switching report={lastSwitch} />;
  } else if (mode === "notification" && lastSync) {
    content = <Notification summary={lastSync} />;
  } else {
    content = (
      <HealthPill
        health={health}
        anchor={anchor}
        sync={sync}
        shortcutError={shortcutError}
        switcherKey={switcherKey}
        updateVersion={update?.phase === "ready" ? update.version : null}
        onOpen={(filter) => {
          setSwitcherFilter(filter);
          setIslandMode("switcher");
        }}
        onSync={() => api.syncAll().catch((e) => console.error("sync_all falhou", e))}
        onAddRepo={() => api.openManager("add")}
        onSettings={() => api.openManager("repos")}
      />
    );
  }

  return (
    <div className="island" ref={islandRef}>
      {content}
    </div>
  );
}

export default App;
