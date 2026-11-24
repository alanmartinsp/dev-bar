/** `C:\Users\alan\repos\crm-api` → `…\repos\crm-api`; caminhos curtos ficam inteiros. */
export function shortPath(path: string) {
  const parts = path.split(/[\\/]/).filter(Boolean);
  return parts.length > 3 ? `…\\${parts.slice(-2).join("\\")}` : path;
}
