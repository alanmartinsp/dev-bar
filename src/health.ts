import type { StoredStatus } from "./api";

/** Grupos da pílula de saúde e dos filtros do trocador. */
export type HealthCategory = "ok" | "atras" | "alterado" | "problema";

/** Em qual grupo um repo entra; `null` enquanto o status não foi calculado. */
export function categoryOf(status: StoredStatus | null | undefined): HealthCategory | null {
  if (!status) return null;
  if (status.state === "conflito" || status.state === "rebase") return "problema";
  if (status.error && status.state === "em_dia") return "problema";
  if (status.state === "atras") return "atras";
  if (status.state === "alterado") return "alterado";
  return "ok";
}

export type Health = Record<HealthCategory, number> & {
  /** Repos cadastrados. */
  total: number;
  /** Fetch mais recente entre todos os repos (ISO 8601). */
  lastFetch: string | null;
};

/** Resumo de todos os repos cadastrados, para a pílula. */
export function computeHealth(statuses: StoredStatus[], repoIds: number[]): Health {
  const health: Health = {
    ok: 0,
    atras: 0,
    alterado: 0,
    problema: 0,
    total: repoIds.length,
    lastFetch: null,
  };
  const byRepo = new Map(statuses.map((s) => [s.repo_id, s]));
  for (const id of repoIds) {
    const status = byRepo.get(id);
    const category = categoryOf(status);
    if (category) health[category] += 1;
    if (status?.fetched_at && (!health.lastFetch || status.fetched_at > health.lastFetch)) {
      health.lastFetch = status.fetched_at;
    }
  }
  return health;
}

export const CATEGORY_LABEL: Record<HealthCategory, string> = {
  ok: "Em dia",
  atras: "Atrasados",
  alterado: "Alterados",
  problema: "Com problema",
};
