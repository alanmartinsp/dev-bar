import { useEffect, useState } from "react";
import {
  api,
  CURRENT_CHANGED,
  onEvent,
  REPOS_CHANGED,
  STATUS_CHANGED,
  type Project,
  type StoredStatus,
} from "../api";

/**
 * Projeto atual (o último aberto pela ilha) com o último status conhecido.
 * Atualiza quando o projeto muda, quando o cadastro muda e quando chega um
 * status novo do repo atual.
 */
export function useCurrentProject() {
  const [project, setProject] = useState<Project | null>(null);
  const [loaded, setLoaded] = useState(false);

  useEffect(() => {
    const load = () =>
      api
        .currentProject()
        .then((p) => {
          setProject(p);
          setLoaded(true);
        })
        .catch((e) => console.error("current_project falhou", e));

    load();
    const offCurrent = onEvent(CURRENT_CHANGED, load);
    const offRepos = onEvent(REPOS_CHANGED, load);
    const offStatus = onEvent<StoredStatus>(STATUS_CHANGED, (status) =>
      setProject((p) => (p && p.repo.id === status.repo_id ? { ...p, status } : p)),
    );
    return () => {
      offCurrent();
      offRepos();
      offStatus();
    };
  }, []);

  return { project, loaded };
}
