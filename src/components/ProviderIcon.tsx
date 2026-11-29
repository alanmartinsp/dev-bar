import { ExternalLink, Github } from "lucide-react";
import type { Provider } from "../provider";

/** Logos que o lucide não tem (traçados do Simple Icons, 24×24). */
const BITBUCKET =
  "M.778 1.213a.768.768 0 00-.768.892l3.263 19.81c.084.5.515.868 1.022.873H19.95a.772.772 0 00.77-.646l3.27-20.03a.768.768 0 00-.768-.891zM14.52 15.53H9.522L8.17 8.466h7.561z";
const AZURE_DEVOPS =
  "M0 8.877L2.247 5.91l8.405-3.416V.022l7.37 5.393L2.966 8.338v8.225L0 15.707zm24-4.45v14.651l-5.753 4.9-9.303-3.057v3.056l-5.978-7.416 15.057 1.798V5.415z";

/** Ícone do serviço que hospeda o repo; link externo quando é desconhecido. */
export function ProviderIcon({ provider, size }: { provider: Provider | null; size: number }) {
  if (provider === "github") return <Github size={size} aria-hidden="true" />;
  if (provider === null) return <ExternalLink size={size} aria-hidden="true" />;
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
      <path d={provider === "bitbucket" ? BITBUCKET : AZURE_DEVOPS} />
    </svg>
  );
}
