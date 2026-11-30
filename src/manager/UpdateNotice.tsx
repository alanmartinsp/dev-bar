import { useState } from "react";
import { ChevronRight, Download } from "lucide-react";
import { api, errorText, type UpdateStatus } from "../api";
import { parseNotes } from "../releaseNotes";

/**
 * Faixa no topo da janela quando há uma versão nova já baixada. Nada reinicia
 * até a pessoa clicar.
 */
export function UpdateNotice({ status }: { status: UpdateStatus }) {
  const [installing, setInstalling] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [showNotes, setShowNotes] = useState(false);

  if (status.phase !== "ready") return null;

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
        <Download size={16} aria-hidden="true" />
        <span className="update__text">
          <strong>Atualização pronta</strong> · a versão {status.version} já foi baixada
        </span>
        {status.notes.length > 0 && (
          <button
            type="button"
            className="update__toggle"
            aria-expanded={showNotes}
            onClick={() => setShowNotes((v) => !v)}
          >
            <ChevronRight size={14} aria-hidden="true" />O que mudou
          </button>
        )}
        <span className="spacer" />
        <button
          type="button"
          className="btn btn--small btn--primary"
          disabled={installing}
          onClick={install}
        >
          {installing ? "Reiniciando…" : "Reiniciar e atualizar"}
        </button>
      </div>
      {error && <p className="srow__error">{error}</p>}
      {showNotes && (
        <div className="update__notes">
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
        </div>
      )}
    </section>
  );
}
