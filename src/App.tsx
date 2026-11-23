import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Pill } from "./components/Pill";
import { Switcher } from "./components/Switcher";
import { useIslandSize } from "./hooks/useIslandSize";
import { useCurrentProject } from "./hooks/useCurrentProject";
import { closeSwitcher, islandStatus, MODE_EVENT, type Mode } from "./core";
import "./App.css";

function App() {
  const islandRef = useRef<HTMLDivElement>(null);
  const [mode, setMode] = useState<Mode>("pill");
  const [shortcutError, setShortcutError] = useState<string | null>(null);
  const { project, loaded } = useCurrentProject();
  useIslandSize(islandRef);

  useEffect(() => {
    const unlisten = listen<Mode>(MODE_EVENT, (e) => setMode(e.payload));
    islandStatus()
      .then((s) => {
        setMode(s.mode);
        setShortcutError(s.shortcut_error);
      })
      .catch((err) => console.error("island_status falhou", err));
    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  return (
    <div className="island" ref={islandRef}>
      {mode === "switcher" ? (
        <Switcher onClose={() => closeSwitcher()} onSwitched={() => {}} />
      ) : (
        <Pill project={project} loaded={loaded} shortcutError={shortcutError} />
      )}
    </div>
  );
}

export default App;
