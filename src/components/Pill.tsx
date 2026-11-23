import type { Project } from "../api";
import { useSyncProgress } from "../hooks/useSyncProgress";
import { statusText } from "../statusText";

type PillProps = {
  project: Project | null;
  loaded: boolean;
  shortcutError: string | null;
  /** Atalho do trocador, para o convite "Escolha um projeto". */
  switcherKey: string;
  /** Clique na pílula abre a ilha expandida. */
  onOpen?: () => void;
};

/** Pílula em repouso: projeto, branch e status do projeto atual. */
export function Pill({ project, loaded, shortcutError, switcherKey, onOpen }: PillProps) {
  const sync = useSyncProgress();
  if (!project) {
    return (
      <div className="pill" role="status">
        <span className="pill__repo pill__repo--empty">
          {loaded ? `Escolha um projeto · ${switcherKey}` : "…"}
        </span>
      </div>
    );
  }

  const text = statusText(project.status, project.repo.default_branch);
  const branch = project.status?.branch ?? "—";
  let short = text.short;
  let tone = text.tone;
  if (shortcutError) {
    short = "atalho indisponível";
    tone = "danger";
  } else if (sync) {
    short = `sincronizando ${sync.done}/${sync.total}`;
    tone = "busy";
  }

  return (
    <button
      type="button"
      className="pill"
      onClick={onOpen}
      title={shortcutError ?? project.status?.error ?? text.long}
      aria-label={`${project.repo.name}, branch ${branch}: ${text.long}. Abrir detalhes`}
    >
      <span className={`pill__dot tone-${tone}`} aria-hidden="true" />
      <span className="pill__repo">{project.repo.name}</span>
      <span className="pill__branch">{branch}</span>
      <span className={`pill__status tone-${tone}`}>{short}</span>
    </button>
  );
}
