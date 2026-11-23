import type { StoredStatus } from "./api";

/** Tom visual de um status. A cor nunca é o único sinal: sempre há texto. */
export type Tone = "ok" | "warn" | "info" | "busy" | "danger" | "muted";

export type StatusText = {
  /** Texto curto da pílula (`✓ em dia`, `↓12`, `⚠ conflito`). */
  short: string;
  /** Texto por extenso da ilha expandida. */
  long: string;
  tone: Tone;
};

/** Resume um erro do núcleo em poucas palavras para a pílula. */
function shortError(error: string): string {
  if (error.includes("não existe mais")) return "pasta não encontrada";
  if (error.includes("fetch falhou")) return "remoto inacessível";
  if (error.includes("origin/")) return "branch padrão?";
  return "erro";
}

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

/** Textos do status de um repo; `defaultBranch` aparece no texto de "atrás". */
export function statusText(status: StoredStatus | null, defaultBranch: string): StatusText {
  if (!status) return { short: "…", long: "Status ainda não calculado", tone: "muted" };

  if (status.error && status.state === "em_dia") {
    return { short: `⚠ ${shortError(status.error)}`, long: status.error, tone: "danger" };
  }

  switch (status.state) {
    case "conflito":
      return { short: "⚠ conflito", long: "Conflito de merge para resolver", tone: "danger" };
    case "rebase":
      return { short: "⟳ rebase", long: "Rebase ou merge em andamento", tone: "busy" };
    case "alterado":
      return {
        short: `● ${status.dirty_files} alterado${status.dirty_files === 1 ? "" : "s"}`,
        long: plural(status.dirty_files, "arquivo alterado", "arquivos alterados"),
        tone: "info",
      };
    case "atras":
      return {
        short: `↓${status.behind}`,
        long: `${plural(status.behind, "commit", "commits")} atrás da ${defaultBranch}`,
        tone: "warn",
      };
    case "em_dia":
      return { short: "✓ em dia", long: `Em dia com a ${defaultBranch}`, tone: "ok" };
  }
}

/** "há 4 dias", "há 2 h", "agora" a partir de uma data ISO. */
export function timeAgo(iso: string | null | undefined, now = Date.now()): string {
  if (!iso) return "nunca";
  const diff = Math.max(0, now - new Date(iso).getTime());
  const min = Math.floor(diff / 60_000);
  if (min < 1) return "agora";
  if (min < 60) return `há ${min} min`;
  const h = Math.floor(min / 60);
  if (h < 24) return `há ${h} h`;
  const d = Math.floor(h / 24);
  return `há ${plural(d, "dia", "dias")}`;
}

/**
 * Motivo para o Pull estar indisponível, ou `null` se parece seguro.
 * O núcleo confere de novo antes de executar; aqui é só para desabilitar o
 * botão e explicar o porquê.
 */
export function pullBlocker(status: StoredStatus | null, defaultBranch: string): string | null {
  if (!status) return "status ainda não calculado";
  if (status.error?.includes("não existe mais")) return "a pasta do repositório não existe mais";
  switch (status.state) {
    case "conflito":
    case "rebase":
      return "rebase, merge ou conflito em andamento";
    case "alterado":
      return `${plural(status.dirty_files, "arquivo alterado", "arquivos alterados")}: faça commit antes do pull`;
  }
  if (status.branch !== defaultBranch) {
    return `na branch ${status.branch ?? "(HEAD destacado)"}, não na ${defaultBranch}`;
  }
  return null;
}
