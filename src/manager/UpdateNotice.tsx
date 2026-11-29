import { useState } from "react";
import { Download } from "lucide-react";
import { api, errorText, type UpdateStatus } from "../api";
import { parseNotes } from "../releaseNotes";

/** Aviso "Atualização pronta": nada reinicia até a pessoa clicar. */
export function UpdateNotice({ status }: { status: UpdateStatus }) {
  const [installing, setInstalling] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [hidden, setHidden] = useState(false);

  if (status.phase !== "ready" || hidden) return null;

  const install = () => {
    setInstalling(true);
    setError(null);
    api
      .installUpdate()
      .catch((e) => setError(errorText(e)))
      .finally(() => setInstalling(false));
  };

  return (
    <section className="update" role="status" aria-label="Atualização pronta">
      <div className="update__head">
        <Download size={18} aria-hidden="true" />
        <span className="update__text">
          <strong>Atualização pronta</strong>
          <span className="hint">A versão {status.version} já foi baixada.</span>
        </span>
        <button type="button" className="btn" onClick={() => setHidden(true)}>
          Depois
        </button>
        <button type="button" className="btn btn--primary" disabled={installing} onClick={install}>
          {installing ? "Reiniciando…" : "Reiniciar e atualizar"}
        </button>
      </div>
      {error && <p className="srow__error">{error}</p>}
      {status.notes.length > 0 && (
        <details className="update__notes" open>
          <summary>O que mudou</summary>
          {status.notes.map((n) => (
            <div key={n.version}>
              {status.notes.length > 1 && <h3>Versão {n.version}</h3>}
              {parseNotes(n.text).map((block, i) => (
                <p key={i} className={`update__${block.kind}`}>
                  {block.spans.map((s, j) =>
                    s.strong ? <strong key={j}>{s.text}</strong> : <span key={j}>{s.text}</span>,
                  )}
                </p>
              ))}
            </div>
          ))}
        </details>
      )}
    </section>
  );
}
