import { Pill } from "./components/Pill";
import "./App.css";

/** Dados fixos até o status real chegar do núcleo (marco 2). */
const SAMPLE = { repo: "datalake-ingestion", branch: "master", status: "↓12" };

function App() {
  return <Pill repo={SAMPLE.repo} branch={SAMPLE.branch} status={SAMPLE.status} />;
}

export default App;
