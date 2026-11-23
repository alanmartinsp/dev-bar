import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Pill } from "./components/Pill";
import { Switcher } from "./components/Switcher";
import { useIslandSize } from "./hooks/useIslandSize";
import { closeSwitcher, islandStatus, MODE_EVENT, type Mode, type SwitchReport } from "./core";
import "./App.css";

/** Dados fixos até o status real chegar do núcleo (marco 2). */
const SAMPLE = { repo: "datalake-ingestion", branch: "master", status: "↓12" };

function App() {
  const islandRef = useRef<HTMLDivElement>(null);
  const [mode, setMode] = useState<Mode>("pill");
  const [shortcutError, setShortcutError] = useState<string | null>(null);
  const [lastSwitch, setLastSwitch] = useState<SwitchReport | null>(null);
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

  // Validação da T07: a pílula mostra o projeto da última troca e o tempo gasto.
  const repo = lastSwitch?.name ?? SAMPLE.repo;
  let status = SAMPLE.status;
  let title: string | undefined;
  if (shortcutError) {
    status = "atalho indisponível";
    title = shortcutError;
  } else if (lastSwitch) {
    status = lastSwitch.errors.length ? "falhou" : `${(lastSwitch.elapsed_ms / 1000).toFixed(2)} s`;
    title = lastSwitch.errors.join("\n") || undefined;
  }

  return (
    <div className="island" ref={islandRef}>
      {mode === "switcher" ? (
        <Switcher onClose={() => closeSwitcher()} onSwitched={setLastSwitch} />
      ) : (
        <Pill repo={repo} branch={SAMPLE.branch} status={status} title={title} />
      )}
    </div>
  );
}

export default App;
