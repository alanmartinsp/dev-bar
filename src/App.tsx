import { useRef } from "react";
import { Pill } from "./components/Pill";
import { useIslandSize } from "./hooks/useIslandSize";
import "./App.css";

/** Dados fixos até o status real chegar do núcleo (marco 2). */
const SAMPLE = { repo: "datalake-ingestion", branch: "master", status: "↓12" };

function App() {
  const islandRef = useRef<HTMLDivElement>(null);
  useIslandSize(islandRef);

  return (
    <div className="island" ref={islandRef}>
      <Pill repo={SAMPLE.repo} branch={SAMPLE.branch} status={SAMPLE.status} />
    </div>
  );
}

export default App;
