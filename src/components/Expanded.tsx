import { useEffect, useRef, useState } from "react";
import { api, errorText, type Project } from "../api";
import { closeSwitcher, openTerminal, openVscode, setIslandMode } from "../core";
import { pullBlocker, statusText, timeAgo } from "../statusText";
import { useSyncProgress } from "../hooks/useSyncProgress";

type ExpandedProps = {
  project: Project;
  /** Atalho do trocador mostrado no botão "Trocar projeto". */
  switcherKey: string;
};

/**
 * Ilha expandida (T17): contexto do projeto atual e ações rápidas.
 * Pull (T24), Abrir repositório (T27) e Sincronizar todos (T25).
 */
export function Expanded({ project, switcherKey }: ExpandedProps) {
  const rootRef = useRef<HTMLDivElement>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [pulling, setPulling] = useState(false);
  const { repo, status, group } = project;
  const text = statusText(status, repo.default_branch);
  const last = status?.last_commit;
  const blocker = pullBlocker(status, repo.default_branch);
  const sync = useSyncProgress();

  const pull = () => {
    setPulling(true);
    setError(null);
    setNotice(null);
    api
      .pullRepo(repo.id)
      .then(({ commits }) =>
        setNotice(
          commits === 0
            ? `Já estava em dia com a ${repo.default_branch}.`
            : `${commits} ${commits === 1 ? "commit trazido" : "commits trazidos"} da ${repo.default_branch}.`,
        ),
      )
      .catch((e) => setError(errorText(e)))
      .finally(() => setPulling(false));
  };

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
        <button
          className={`action ${status?.state === "atras" && !blocker ? "action--hot" : ""}`}
          disabled={!!blocker || pulling}
          title={blocker ?? `Pull fast-forward da origin/${repo.default_branch}`}
          onClick={pull}
        >
          <span aria-hidden="true">↓</span>
          {pulling ? "Atualizando…" : "Pull"}
        </button>
        <button className="action" onClick={() => run(openVscode(repo.path))}>
          <span aria-hidden="true">&lt;/&gt;</span>VS Code
        </button>
        <button className="action" onClick={() => run(openTerminal(repo.path))}>
          <span aria-hidden="true">&gt;_</span>Terminal
        </button>
        <button
          className="action"
          disabled={!repo.remote_url}
          title={repo.remote_url ?? "O repositório não tem remoto origin"}
          onClick={() => run(api.openRepoPage(repo.id))}
        >
          <span aria-hidden="true">↗</span>Abrir repositório
        </button>
      </div>

      {blocker && status?.state !== "em_dia" && (
        <p className="expanded__hint">Pull indisponível: {blocker}.</p>
      )}
      {notice && <p className="expanded__notice">{notice}</p>}
      {error && <p className="expanded__error">{error}</p>}

      <div className="expanded__footer">
        <button className="btn-wide btn-wide--primary" onClick={() => setIslandMode("switcher")}>
          Trocar projeto · {switcherKey}
        </button>
        <button
          className="btn-wide"
          disabled={!!sync}
          title="Fetch em todos e pull só nos repos limpos na branch padrão"
          onClick={() => api.syncAll().catch((e) => setError(errorText(e)))}
        >
          {sync ? `Sincronizando ${sync.done}/${sync.total}…` : "Sincronizar todos"}
        </button>
      </div>
    </div>
  );
}
