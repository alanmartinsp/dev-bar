import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Pill } from "./components/Pill";
import { Switcher } from "./components/Switcher";
import { useIslandSize } from "./hooks/useIslandSize";
import { closeSwitcher, islandStatus, MODE_EVENT, type Mode } from "./core";
import "./App.css";

/** Dados fixos até o status real chegar do núcleo (marco 2). */
const SAMPLE = { repo: "datalake-ingestion", branch: "master", status: "↓12" };

function App() {
  const islandRef = useRef<HTMLDivElement>(null);
  const [mode, setMode] = useState<Mode>("pill");
  const [shortcutError, setShortcutError] = useState<string | null>(null);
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
        <Switcher onClose={() => closeSwitcher()} />
      ) : (
        <Pill
          repo={SAMPLE.repo}
          branch={SAMPLE.branch}
          status={shortcutError ? "atalho indisponível" : SAMPLE.status}
          title={shortcutError ?? undefined}
        />
      )}
    </div>
  );
}

export default App;
