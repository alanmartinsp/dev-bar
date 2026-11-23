import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Pill } from "./components/Pill";
import { Expanded } from "./components/Expanded";
import { Switcher } from "./components/Switcher";
import { useIslandSize } from "./hooks/useIslandSize";
import { useCurrentProject } from "./hooks/useCurrentProject";
import { closeSwitcher, islandStatus, MODE_EVENT, setIslandMode, type Mode } from "./core";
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

  let content;
  if (mode === "switcher") {
    content = <Switcher onClose={() => closeSwitcher()} onSwitched={() => {}} />;
  } else if (mode === "expanded" && project) {
    content = <Expanded project={project} />;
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
