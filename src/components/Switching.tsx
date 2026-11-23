import { useEffect } from "react";
import { setIslandMode, type SwitchReport } from "../core";
import { statusText } from "../statusText";

type SwitchingProps = {
  report: SwitchReport;
};

/** Tempo na tela quando tudo deu certo. */
const AUTO_CLOSE_MS = 2200;

/**
 * Estado "Trocando" (T22): o que foi feito na troca de projeto.
 * Volta sozinho para a pílula se tudo deu certo; com erro, fica até um clique.
 */
export function Switching({ report }: SwitchingProps) {
  const failed = report.errors.length > 0;
  const text = statusText(report.status, report.default_branch);

  useEffect(() => {
    if (failed) return;
    const timer = window.setTimeout(() => setIslandMode("pill"), AUTO_CLOSE_MS);
    return () => window.clearTimeout(timer);
  }, [failed, report]);

  const vscode =
    report.vscode === "focused"
      ? "janela já aberta trazida para frente"
      : report.vscode === "opened"
        ? "aberto com code <pasta>"
        : "não abriu";

  return (
    <button
      type="button"
      className={`switching ${failed ? "switching--failed" : ""}`}
      onClick={() => setIslandMode("pill")}
      aria-live="polite"
      title="Clique para fechar"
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
      <ul className="switching__steps">
        <li className={report.vscode ? "ok" : "fail"}>
          <span aria-hidden="true">{report.vscode ? "✓" : "✕"}</span> VS Code: {vscode}
        </li>
        <li className={report.terminal ? "ok" : "fail"}>
          <span aria-hidden="true">{report.terminal ? "✓" : "✕"}</span> Terminal:{" "}
          {report.terminal ? `janela ${report.terminal}` : "não abriu"}
        </li>
        {report.status && (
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
    </button>
  );
}
