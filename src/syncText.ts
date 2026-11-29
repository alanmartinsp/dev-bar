import type { SyncOutcome, SyncSummary } from "./api";

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

/** Frase do resumo: "4 repos atualizados, 3 precisam de você". */
export function summaryLine(s: SyncSummary): string {
  const parts: string[] = [];
  if (s.updated) parts.push(plural(s.updated, "repo atualizado", "repos atualizados"));
  if (s.needs_you)
    parts.push(`${s.needs_you} ${s.needs_you === 1 ? "precisa" : "precisam"} de você`);
  if (s.errors) parts.push(`${s.errors} com erro`);
  if (parts.length === 0) return "Tudo em dia";
  return parts.join(", ");
}

/** Frase do resultado de sincronizar um repo só. */
export function outcomeLine(o: SyncOutcome): string {
  switch (o.kind) {
    case "updated":
      return `Sincronizado: ${plural(o.commits, "commit trazido", "commits trazidos")}.`;
    case "up_to_date":
      return "Sincronizado: já estava em dia.";
    case "needs_you":
      return `Fetch feito, mas o pull precisa de você: ${o.reason}.`;
    case "error":
      return `Não foi possível sincronizar: ${o.message}`;
  }
}

export { plural };
