import { useEffect, useRef, useState } from "react";
import { errorText, type Project } from "../api";
import { closeSwitcher, openTerminal, openVscode, setIslandMode } from "../core";
import { statusText, timeAgo } from "../statusText";

type ExpandedProps = {
  project: Project;
};

/**
 * Ilha expandida (T17): contexto do projeto atual e ações rápidas.
 * Pull, Abrir repositório e Sincronizar todos chegam no marco 4.
 */
export function Expanded({ project }: ExpandedProps) {
  const rootRef = useRef<HTMLDivElement>(null);
  const [error, setError] = useState<string | null>(null);
  const { repo, status, group } = project;
  const text = statusText(status, repo.default_branch);
  const last = status?.last_commit;

  useEffect(() => {
    rootRef.current?.focus();
  }, []);

  const run = (action: Promise<unknown>) =>
    action.then(() => setError(null)).catch((e) => setError(errorText(e)));

  return (
    <div
      ref={rootRef}
      className="expanded"
      tabIndex={-1}
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          e.preventDefault();
          closeSwitcher();
        }
      }}
    >
      <header className="expanded__head">
        <div>
          <p className="expanded__kicker">
            {group ?? "Sem grupo"} · último fetch {timeAgo(status?.fetched_at)}
          </p>
          <h1 className="expanded__name">{repo.name}</h1>
        </div>
        <button
          className="icon-btn"
          aria-label="Recolher"
          title="Recolher (Esc)"
          onClick={() => setIslandMode("pill")}
        >
          ⌃
        </button>
      </header>

      <div className="expanded__chips">
        <span className="chip chip--mono">⎇ {status?.branch ?? "—"}</span>
        <span className={`chip tone-${text.tone}`}>{text.long}</span>
      </div>

      {status?.error && <p className="expanded__error">{status.error}</p>}
      {last && (
        <p className="expanded__commit">
          último commit: {last.sha} {last.message} ({timeAgo(last.at)})
        </p>
      )}

      <div className="actions">
        <button className="action" disabled title="Chega no marco 4">
          <span aria-hidden="true">↓</span>Pull
        </button>
        <button className="action" onClick={() => run(openVscode(repo.path))}>
          <span aria-hidden="true">&lt;/&gt;</span>VS Code
        </button>
        <button className="action" onClick={() => run(openTerminal(repo.path))}>
          <span aria-hidden="true">&gt;_</span>Terminal
        </button>
        <button className="action" disabled title="Chega no marco 4">
          <span aria-hidden="true">↗</span>Abrir repositório
        </button>
      </div>

      {error && <p className="expanded__error">{error}</p>}

      <div className="expanded__footer">
        <button className="btn-wide btn-wide--primary" onClick={() => setIslandMode("switcher")}>
          Trocar projeto · Ctrl+Alt+J
        </button>
        <button className="btn-wide" disabled title="Chega no marco 4">
          Sincronizar todos
        </button>
      </div>
    </div>
  );
}
