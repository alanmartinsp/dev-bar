import type { Project } from "../api";

type PillProps = {
  project: Project | null;
  loaded: boolean;
  shortcutError: string | null;
};

/** Pílula em repouso: projeto, branch e status do projeto atual. */
export function Pill({ project, loaded, shortcutError }: PillProps) {
  if (!project) {
    return (
      <div className="pill" role="status">
        <span className="pill__repo pill__repo--empty">
          {loaded ? "Escolha um projeto · Ctrl+Alt+J" : "…"}
        </span>
      </div>
    );
  }

  const status = project.status;
  const branch = status?.branch ?? "—";
  const label = shortcutError ? "atalho indisponível" : (status?.state ?? "…");

  return (
    <div className="pill" role="status" title={shortcutError ?? status?.error ?? undefined}>
      <span className="pill__dot" aria-hidden="true" />
      <span className="pill__repo">{project.repo.name}</span>
      <span className="pill__branch">{branch}</span>
      <span className="pill__status">{label}</span>
    </div>
  );
}
