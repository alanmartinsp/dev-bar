/** Iniciais do projeto: `my-finance-app` → `MF`, `dev-bar` → `DB`, `glue` → `GL`. */
export function initials(name: string): string {
  const words = name.split(/[-_.\s/]+/).filter(Boolean);
  if (words.length >= 2) return (words[0][0] + words[1][0]).toUpperCase();
  return (words[0] ?? "?").slice(0, 2).toUpperCase();
}

/** Cor estável por nome, para cada projeto ter sempre o mesmo avatar. */
export function avatarColors(name: string): { bg: string; fg: string } {
  let hash = 0;
  for (const ch of name) hash = (hash * 31 + ch.charCodeAt(0)) >>> 0;
  const hue = hash % 360;
  return { bg: `hsl(${hue} 45% 22%)`, fg: `hsl(${hue} 85% 78%)` };
}
