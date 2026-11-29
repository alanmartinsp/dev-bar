import { useEffect } from "react";
import type { SyncSummary } from "../api";
import { setIslandMode } from "../core";
import { plural, summaryLine } from "../syncText";

type NotificationProps = {
  summary: SyncSummary;
};

/** Mais tempo na tela quando há repos pedindo atenção. */
const CLOSE_MS = 5000;
const ATTENTION_CLOSE_MS = 12000;

/**
 * Notificação do "Sincronizar todos" (T26). Não rouba o foco; volta sozinha
 * para a barra recolhida ou fecha com um clique.
 */
export function Notification({ summary }: NotificationProps) {
  const attention = summary.items.filter(
    (i) => i.outcome.kind === "needs_you" || i.outcome.kind === "error",
  );

  useEffect(() => {
    const delay = attention.length ? ATTENTION_CLOSE_MS : CLOSE_MS;
    const timer = window.setTimeout(() => setIslandMode("pill"), delay);
    return () => window.clearTimeout(timer);
  }, [attention.length, summary]);

  return (
    <div
      className="notification"
      role="status"
      aria-live="polite"
      title="Clique para fechar"
      onClick={() => setIslandMode("pill")}
    >
      <p className="notification__title">
        <span aria-hidden="true">{attention.length ? "⚠" : "✓"}</span> {summaryLine(summary)}
      </p>
      <p className="notification__sub">
        {plural(summary.items.length, "repo verificado", "repos verificados")}
        {summary.up_to_date > 0 && ` · ${summary.up_to_date} já em dia`}
      </p>
      {attention.length > 0 && (
        <ul className="notification__list">
          {attention.map((item) => (
            <li key={item.repo_id}>
              <span className="notification__name">{item.name}</span>
              <span className="notification__reason">
                {item.outcome.kind === "needs_you"
                  ? item.outcome.reason
                  : item.outcome.kind === "error"
                    ? item.outcome.message
                    : ""}
              </span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
