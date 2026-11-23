/**
 * Busca aproximada simples para o trocador.
 *
 * - Trecho contínuo vale mais que letras soltas (`heart` → `heartbeat-lambda`).
 * - Início do nome ou de uma palavra (`-`, `_`, `/`, espaço) vale mais.
 * - Letras soltas na ordem também casam (`crmapi` → `crm-api`), com penalidade
 *   pelos buracos entre elas.
 */
export function fuzzyScore(query: string, text: string): number | null {
  const q = query.trim().toLowerCase();
  const t = text.toLowerCase();
  if (!q) return 0;

  const at = t.indexOf(q);
  if (at >= 0) {
    const boundary = at === 0 || /[-_/\s.]/.test(t[at - 1]);
    return 1000 - at + (at === 0 ? 300 : boundary ? 150 : 0) - (t.length - q.length);
  }

  let score = 500;
  let ti = 0;
  let prev = -1;
  for (const ch of q) {
    if (ch === " ") continue;
    const found = t.indexOf(ch, ti);
    if (found < 0) return null;
    if (prev >= 0) score -= (found - prev - 1) * 10;
    if (found === 0 || /[-_/\s.]/.test(t[found - 1])) score += 15;
    prev = found;
    ti = found + 1;
  }
  return score - (t.length - q.length);
}

/**
 * Filtra e ordena itens pelo melhor casamento entre o nome e o grupo.
 * O grupo pesa menos que o nome.
 */
export function fuzzyFilter<T>(
  items: T[],
  query: string,
  fields: (item: T) => { name: string; group?: string | null },
): T[] {
  if (!query.trim()) return items;
  const scored: { item: T; score: number; name: string }[] = [];
  for (const item of items) {
    const { name, group } = fields(item);
    const byName = fuzzyScore(query, name);
    const byGroup = group ? fuzzyScore(query, group) : null;
    const best = Math.max(byName ?? -Infinity, byGroup === null ? -Infinity : byGroup * 0.8);
    if (best > -Infinity) scored.push({ item, score: best, name });
  }
  scored.sort((a, b) => b.score - a.score || a.name.localeCompare(b.name));
  return scored.map((s) => s.item);
}
