import { useEffect, useRef, useState } from "react";
import { onEvent, SYNC_DONE, type SyncSummary } from "./api";
import { Pill } from "./components/Pill";
import { Expanded } from "./components/Expanded";
import { Switcher } from "./components/Switcher";
import { Switching } from "./components/Switching";
import { Notification } from "./components/Notification";
import { useIslandSize } from "./hooks/useIslandSize";
import { useCurrentProject } from "./hooks/useCurrentProject";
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
  const { project, loaded } = useCurrentProject();
  useIslandSize(islandRef);

  useEffect(() => {
    const offMode = onEvent<Mode>(MODE_EVENT, setMode);
    const offSwitch = onEvent<SwitchReport>(SWITCHED, setLastSwitch);
    const offSync = onEvent<SyncSummary>(SYNC_DONE, setLastSync);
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
    };
  }, []);

  let content;
  if (mode === "switcher") {
    content = <Switcher onClose={() => closeSwitcher()} onSwitched={setLastSwitch} />;
  } else if (mode === "expanded" && project) {
    content = <Expanded project={project} />;
  } else if (mode === "switching" && lastSwitch) {
    content = <Switching report={lastSwitch} />;
  } else if (mode === "notification" && lastSync) {
    content = <Notification summary={lastSync} />;
  } else {
    content = (
      <Pill
        project={project}
        loaded={loaded}
        shortcutError={shortcutError}
        onOpen={() => setIslandMode("expanded")}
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
