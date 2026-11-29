/** Serviço que hospeda o repositório; define o ícone da página do repo. */
export type Provider = "github" | "bitbucket" | "azure";

/** Host de uma URL http(s)/ssh ou de um remoto `git@host:org/repo`. */
function hostOf(url: string): string {
  const withoutScheme = url.trim().replace(/^[a-z+]+:\/\//i, "");
  const authority = withoutScheme.split("/")[0];
  return (authority.split("@").pop() ?? "").split(":")[0].toLowerCase();
}

function fromUrl(url: string | null): Provider | null {
  if (!url) return null;
  const host = hostOf(url);
  if (host.includes("github")) return "github";
  if (host.includes("bitbucket")) return "bitbucket";
  if (host.endsWith("dev.azure.com") || host.endsWith("visualstudio.com")) return "azure";
  return null;
}

/** Serviço do repo: pelo link da página e, se o host não disser, pelo remoto. */
export const providerOf = (repo: {
  page_url: string | null;
  remote_url: string | null;
}): Provider | null => fromUrl(repo.page_url) ?? fromUrl(repo.remote_url);

/** Página que o repo abre no navegador, se houver. */
export const pageOf = (repo: { page_url: string | null; default_page_url: string | null }) =>
  repo.page_url ?? repo.default_page_url;
