import { useEffect, useState } from "react";
import { api, errorText } from "../api";
import { setIslandMode, type SwitchReport } from "../core";
import { pullBlocker, statusText, timeAgo } from "../statusText";

type SwitchingProps = {
  report: SwitchReport;
};

/** Tempo na tela quando tudo deu certo. */
const AUTO_CLOSE_MS = 2200;
/** Com o repo atrasado, o aviso fica mais tempo para ser lido. */
const BEHIND_CLOSE_MS = 6000;

/**
 * Estado "Trocando" (T22): o que foi feito na troca de projeto.
 * Volta sozinho para a barra recolhida se tudo deu certo; com erro, fica até um clique.
 * Repo atrás da branch padrão ganha um aviso em destaque (T23), com o pull ali
 * mesmo quando ele é seguro.
 */
export function Switching({ report }: SwitchingProps) {
  const failed = report.errors.length > 0;
  const behind = report.status?.state === "atras" ? report.status.behind : 0;
  const text = statusText(report.status, report.default_branch);
  const blocker = pullBlocker(report.status, report.default_branch);
  /** Pull feito pelo aviso: em andamento, concluído (mensagem) ou com erro. */
  const [pull, setPull] = useState<
    { kind: "idle" } | { kind: "running" } | { kind: "done" | "error"; message: string }
  >({ kind: "idle" });

  const runPull = () => {
    setPull({ kind: "running" });
    api
      .pullRepo(report.repo_id)
      .then(({ commits }) =>
        setPull({
          kind: "done",
          message: `${commits} ${commits === 1 ? "commit trazido" : "commits trazidos"}. Em dia com a ${report.default_branch}.`,
        }),
      )
      .catch((e) => setPull({ kind: "error", message: errorText(e) }));
  };

  useEffect(() => {
    // Com erro (na troca ou no pull) ou com o pull rodando, espera um clique.
    if (failed || pull.kind === "running" || pull.kind === "error") return;
    const delay =
      pull.kind === "done" ? AUTO_CLOSE_MS : behind > 0 ? BEHIND_CLOSE_MS : AUTO_CLOSE_MS;
    const timer = window.setTimeout(() => setIslandMode("pill"), delay);
    return () => window.clearTimeout(timer);
  }, [failed, behind, pull.kind, report]);

  const editor =
    report.editor === "focused"
      ? "janela já aberta trazida para frente"
      : report.editor === "opened"
        ? "aberto na pasta"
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
          {pull.kind === "done" ? (
            <span className="behind__done">✓ {pull.message}</span>
          ) : blocker ? (
            <span className="behind__blocked">Pull indisponível: {blocker}</span>
          ) : (
            <button
              type="button"
              className="behind__btn"
              disabled={pull.kind === "running"}
              onClick={(e) => {
                e.stopPropagation();
                runPull();
              }}
            >
              {pull.kind === "running" ? "Atualizando…" : "Fazer pull agora"}
            </button>
          )}
        </div>
      )}

      <ul className="switching__steps">
        <li className={report.editor ? "ok" : "fail"}>
          <span aria-hidden="true">{report.editor ? "✓" : "✕"}</span> {report.editor_label}:{" "}
          {editor}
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

      {pull.kind === "error" && (
        <p className="switching__errors" role="alert">
          Pull: {pull.message}
        </p>
      )}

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
