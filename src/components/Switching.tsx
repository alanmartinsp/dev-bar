import { useEffect } from "react";
import { setIslandMode, type SwitchReport } from "../core";
import { statusText, timeAgo } from "../statusText";

type SwitchingProps = {
  report: SwitchReport;
};

/** Tempo na tela quando tudo deu certo. */
const AUTO_CLOSE_MS = 2200;
/** Com o repo atrasado, o aviso fica mais tempo para ser lido. */
const BEHIND_CLOSE_MS = 6000;

/**
 * Estado "Trocando" (T22): o que foi feito na troca de projeto.
 * Volta sozinho para a pílula se tudo deu certo; com erro, fica até um clique.
 * Repo atrás da branch padrão ganha um aviso em destaque (T23).
 */
export function Switching({ report }: SwitchingProps) {
  const failed = report.errors.length > 0;
  const behind = report.status?.state === "atras" ? report.status.behind : 0;
  const text = statusText(report.status, report.default_branch);

  useEffect(() => {
    if (failed) return;
    const delay = behind > 0 ? BEHIND_CLOSE_MS : AUTO_CLOSE_MS;
    const timer = window.setTimeout(() => setIslandMode("pill"), delay);
    return () => window.clearTimeout(timer);
  }, [failed, behind, report]);

  const vscode =
    report.vscode === "focused"
      ? "janela já aberta trazida para frente"
      : report.vscode === "opened"
        ? "aberto com code <pasta>"
        : "não abriu";

  return (
    <div
      className={`switching ${failed ? "switching--failed" : ""}`}
      role="status"
      aria-live="polite"
      title="Clique para fechar"
      onClick={() => setIslandMode("pill")}
    >
      <p className="switching__title">
        {report.from && (
          <>
            <span className="switching__from">{report.from}</span>
            <span aria-hidden="true"> → </span>
          </>
        )}
        <span className="switching__to">{report.name}</span>
      </p>

      {behind > 0 && (
        <div className="behind" role="alert">
          <p className="behind__text">
            <strong>
              ⚠ {behind} {behind === 1 ? "commit" : "commits"} atrás da {report.default_branch}
            </strong>{" "}
            · último fetch {timeAgo(report.status?.fetched_at)}
          </p>
          <button
            type="button"
            className="behind__btn"
            onClick={(e) => {
              e.stopPropagation();
              setIslandMode("expanded");
            }}
          >
            Ver detalhes e fazer pull
          </button>
        </div>
      )}

      <ul className="switching__steps">
        <li className={report.vscode ? "ok" : "fail"}>
          <span aria-hidden="true">{report.vscode ? "✓" : "✕"}</span> VS Code: {vscode}
        </li>
        {report.terminal_requested && (
          <li className={report.terminal ? "ok" : "fail"}>
            <span aria-hidden="true">{report.terminal ? "✓" : "✕"}</span> Terminal:{" "}
            {report.terminal
              ? `comandos ao abrir rodando na janela ${report.terminal}`
              : "não abriu"}
          </li>
        )}
        {report.status && behind === 0 && (
          <li className="ok">
            <span aria-hidden="true">•</span> Status:{" "}
            <span className={`switching__status tone-${text.tone}`}>{text.long}</span>
          </li>
        )}
      </ul>

      {failed && (
        <div className="switching__errors" role="alert">
          {report.errors.map((e) => (
            <p key={e}>{e}</p>
          ))}
          <p className="switching__hint">Clique para fechar.</p>
        </div>
      )}
    </div>
  );
}
