import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import "./App.css";

type PongEvent = { message: string };

function App() {
  const [reply, setReply] = useState<string>("…");
  const [event, setEvent] = useState<string>("…");

  useEffect(() => {
    const unlisten = listen<PongEvent>("pong", (e) => setEvent(e.payload.message));
    invoke<string>("ping")
      .then(setReply)
      .catch((err) => setReply(`erro: ${String(err)}`));
    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  return (
    <main className="container">
      <h1>dev-bar</h1>
      <p>ping → {reply}</p>
      <p>evento → {event}</p>
    </main>
  );
}

export default App;
