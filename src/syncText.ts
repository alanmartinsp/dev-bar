import type { SyncSummary } from "./api";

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

export { plural };
