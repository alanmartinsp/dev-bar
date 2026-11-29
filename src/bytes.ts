const UNITS = ["B", "KB", "MB", "GB", "TB"];

/** Tamanho legível como no Explorador (base 1024): `1,4 GB`, `350 MB`. */
export function formatBytes(bytes: number): string {
  let value = bytes;
  let unit = 0;
  // 1023,5 já arredondaria para "1024": passa para a próxima unidade.
  while (value >= 1023.5 && unit < UNITS.length - 1) {
    value /= 1024;
    unit += 1;
  }
  const digits = unit >= 3 && value < 100 ? 1 : 0;
  return `${value.toLocaleString("pt-BR", { maximumFractionDigits: digits })} ${UNITS[unit]}`;
}
