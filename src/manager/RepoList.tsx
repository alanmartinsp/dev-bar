import { useState } from "react";
import { api, errorText, type Group, type Repo } from "../api";

type RepoListProps = {
  repos: Repo[];
  groups: Group[];
  selectedId: number | null;
  onSelect: (repo: Repo) => void;
  onError: (message: string) => void;
};

/**
 * Lista de repos agrupada, na ordem dos grupos, com "Sem grupo" no fim.
 * Grupos aparecem mesmo vazios, para poderem ser renomeados ou removidos.
 */
export function RepoList({ repos, groups, selectedId, onSelect, onError }: RepoListProps) {
  const ungrouped = repos.filter((r) => r.group_id === null);

  return (
    <div className="repo-list">
      {groups.map((group) => (
        <section key={group.id} className="repo-list__group">
          <GroupHeader
            group={group}
            count={repos.filter((r) => r.group_id === group.id).length}
            onError={onError}
          />
          <RepoItems
            repos={repos.filter((r) => r.group_id === group.id)}
            selectedId={selectedId}
            onSelect={onSelect}
          />
        </section>
      ))}
      {ungrouped.length > 0 && (
        <section className="repo-list__group">
          <h2 className="repo-list__title">Sem grupo · {ungrouped.length}</h2>
          <RepoItems repos={ungrouped} selectedId={selectedId} onSelect={onSelect} />
        </section>
      )}
    </div>
  );
}

function RepoItems({
  repos,
  selectedId,
  onSelect,
}: Pick<RepoListProps, "repos" | "selectedId" | "onSelect">) {
  return (
    <ul>
      {repos.map((repo) => (
        <li key={repo.id}>
          <button
            className="repo-list__item"
            aria-current={repo.id === selectedId}
            onClick={() => onSelect(repo)}
          >
            <span className="repo-list__name">{repo.name}</span>
            <span className="repo-list__path">{shortPath(repo.path)}</span>
            {repo.pinned && <span className="repo-list__pin">fixado</span>}
            {repo.missing && <span className="repo-list__warn">⚠ pasta não encontrada</span>}
          </button>
        </li>
      ))}
    </ul>
  );
}

type Mode = "view" | "rename" | "confirm-delete";

/** Cabeçalho do grupo com renomear e remover (os repos ficam sem grupo). */
function GroupHeader({
  group,
  count,
  onError,
}: {
  group: Group;
  count: number;
  onError: (message: string) => void;
}) {
  const [mode, setMode] = useState<Mode>("view");
  const [name, setName] = useState(group.name);

  const run = (action: Promise<void>) =>
    action.then(() => setMode("view")).catch((e) => onError(errorText(e)));

  if (mode === "rename") {
    return (
      <form
        className="group-head group-head--edit"
        onSubmit={(e) => {
          e.preventDefault();
          run(api.renameGroup(group.id, name));
        }}
      >
        <input
          className="field__input"
          value={name}
          autoFocus
          aria-label="Novo nome do grupo"
          onChange={(e) => setName(e.target.value)}
          onKeyDown={(e) => e.key === "Escape" && setMode("view")}
        />
        <button type="submit" className="btn btn--small btn--primary">
          Salvar
        </button>
      </form>
    );
  }

  if (mode === "confirm-delete") {
    return (
      <div className="group-head group-head--edit">
        <span className="group-head__ask">
          Remover o grupo {group.name}?{count > 0 && ` Os ${count} repos ficam sem grupo.`}
        </span>
        <button className="btn btn--small" onClick={() => setMode("view")}>
          Manter
        </button>
        <button
          className="btn btn--small btn--danger"
          onClick={() => run(api.deleteGroup(group.id))}
        >
          Remover
        </button>
      </div>
    );
  }

  return (
    <div className="group-head">
      <h2 className="repo-list__title">
        {group.name} · {count}
      </h2>
      <span className="group-head__actions">
        <button
          className="btn btn--small"
          onClick={() => {
            setName(group.name);
            setMode("rename");
          }}
        >
          Renomear
        </button>
        <button className="btn btn--small btn--danger" onClick={() => setMode("confirm-delete")}>
          Remover
        </button>
      </span>
    </div>
  );
}

/** `C:\Users\alan\repos\crm-api` → `…\repos\crm-api`. */
function shortPath(path: string) {
  const parts = path.split(/[\\/]/).filter(Boolean);
  return parts.length > 2 ? `…\\${parts.slice(-2).join("\\")}` : path;
}
