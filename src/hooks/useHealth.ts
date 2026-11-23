import { useEffect, useMemo, useState } from "react";
import { api, onEvent, REPOS_CHANGED, STATUS_CHANGED, type StoredStatus } from "../api";
import { computeHealth } from "../health";

/** Resumo da saúde de todos os repos, atualizado a cada status e cadastro. */
export function useHealth() {
  const [statuses, setStatuses] = useState<StoredStatus[]>([]);
  const [repoIds, setRepoIds] = useState<number[]>([]);

  useEffect(() => {
    const load = () =>
      Promise.all([api.listStatuses(), api.listRepos()])
        .then(([s, repos]) => {
          setStatuses(s);
          setRepoIds(repos.map((r) => r.id));
        })
        .catch((e) => console.error("falha ao carregar a saúde dos repos", e));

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

  return useMemo(() => computeHealth(statuses, repoIds), [statuses, repoIds]);
}
