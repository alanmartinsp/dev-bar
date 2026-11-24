import { useEffect, useState } from "react";
import { api, onEvent, REPOS_CHANGED, STATUS_CHANGED, type StoredStatus } from "../api";

/** Último status de cada repo, atualizado a cada `repo-status-changed`. */
export function useStatuses() {
  const [statuses, setStatuses] = useState<StoredStatus[]>([]);

  useEffect(() => {
    const load = () =>
      api
        .listStatuses()
        .then(setStatuses)
        .catch((e) => console.error("list_statuses falhou", e));

    load();
    const offRepos = onEvent(REPOS_CHANGED, load);
    const offStatus = onEvent<StoredStatus>(STATUS_CHANGED, (status) =>
      setStatuses((list) => [...list.filter((s) => s.repo_id !== status.repo_id), status]),
    );
    return () => {
      offRepos();
      offStatus();
    };
  }, []);

  return statuses;
}

/** Fetch mais recente entre todos os repos. */
export function lastFetch(statuses: StoredStatus[]): string | null {
  return statuses.reduce<string | null>(
    (latest, s) => (s.fetched_at && (!latest || s.fetched_at > latest) ? s.fetched_at : latest),
    null,
  );
}
