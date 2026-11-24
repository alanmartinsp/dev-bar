import { useState } from "react";
import {
  AlertTriangle,
  Check,
  FolderPlus,
  Pencil,
  Pin,
  Plus,
  Search,
  Trash2,
  X,
} from "lucide-react";
import { api, errorText, type Group, type Repo, type StoredStatus } from "../api";
import { fuzzyScore } from "../fuzzy";
import { RepoAvatar, StatusChip } from "./repoFields";
import { shortPath } from "./shortPath";

type RepoListProps = {
  repos: Repo[];
  groups: Group[];
  statuses: Map<number, StoredStatus>;
  selectedId: number | null;
  picking: boolean;
  onSelect: (repo: Repo) => void;
  onAdd: () => void;
  onError: (message: string) => void;
};

/**
 * Coluna da esquerda: busca, botão de adicionar e os repos por grupo, na
 * ordem dos grupos, com "Sem grupo" no fim. Grupos aparecem mesmo vazios,
 * para poderem ser renomeados ou removidos.
 */
export function RepoList({
  repos,
  groups,
  statuses,
  selectedId,
  picking,
  onSelect,
  onAdd,
  onError,
}: RepoListProps) {
  const [query, setQuery] = useState("");
  const q = query.trim();
  const groupName = new Map(groups.map((g) => [g.id, g.name]));
  const visible = q
    ? repos.filter(
        (r) =>
          fuzzyScore(q, r.name) !== null ||
          fuzzyScore(q, groupName.get(r.group_id ?? -1) ?? "") !== null ||
          r.path.toLowerCase().includes(q.toLowerCase()),
      )
    : repos;

  const sections = [
    ...groups.map((g) => ({
      group: g as Group | null,
      items: visible.filter((r) => r.group_id === g.id),
    })),
    { group: null, items: visible.filter((r) => r.group_id === null) },
  ].filter((s) => (s.group && !q) || s.items.length > 0);

  return (
    <aside className="side">
      <div className="side__top">
        <label className="search">
          <Search size={15} aria-hidden="true" />
          <input
            placeholder="Buscar repositório…"
            aria-label="Buscar repositório"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => e.key === "Escape" && setQuery("")}
          />
        </label>
        <button
          type="button"
          className="square-btn"
          aria-label="Adicionar repositório"
          title="Adicionar repositório"
          onClick={onAdd}
          disabled={picking}
        >
          <Plus size={18} strokeWidth={2.4} aria-hidden="true" />
        </button>
      </div>

      <div className="side__list">
        {repos.length === 0 && (
          <div className="side__empty">
            <p>Nenhum repositório cadastrado ainda.</p>
            <button type="button" className="btn btn--primary" onClick={onAdd} disabled={picking}>
              <FolderPlus size={15} aria-hidden="true" />
              Adicionar o primeiro
            </button>
          </div>
        )}
        {q && visible.length === 0 && (
          <p className="hint side__none">Nada encontrado para “{q}”.</p>
        )}

        {sections.map(({ group, items }) => (
          <section key={group?.id ?? "none"} className="side__group">
            {group ? (
              <GroupHeader group={group} count={items.length} onError={onError} />
            ) : (
              <h2 className="side__title">Sem grupo · {items.length}</h2>
            )}
            <ul>
              {items.map((repo) => (
                <li key={repo.id}>
                  <button
                    type="button"
                    className="row"
                    aria-current={repo.id === selectedId}
                    onClick={() => onSelect(repo)}
                  >
                    <RepoAvatar name={repo.name} />
                    <span className="row__text">
                      <span className="row__name">
                        {repo.name}
                        {repo.pinned && <Pin size={11} className="row__pin" aria-label="fixado" />}
                      </span>
                      <span className="row__path mono">{shortPath(repo.path)}</span>
                    </span>
                    {repo.missing ? (
                      <span className="status status--danger">
                        <AlertTriangle size={11} aria-hidden="true" /> sem pasta
                      </span>
                    ) : (
                      <StatusChip
                        status={statuses.get(repo.id) ?? null}
                        defaultBranch={repo.default_branch}
                      />
                    )}
                  </button>
                </li>
              ))}
            </ul>
          </section>
        ))}
      </div>

      <div className="side__foot hint">
        <FolderPlus size={14} aria-hidden="true" />
        Arraste uma pasta para cá para adicionar
      </div>
    </aside>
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
        className="group-head"
        onSubmit={(e) => {
          e.preventDefault();
          run(api.renameGroup(group.id, name));
        }}
      >
        <input
          className="input input--small"
          value={name}
          autoFocus
          aria-label="Novo nome do grupo"
          onChange={(e) => setName(e.target.value)}
          onKeyDown={(e) => e.key === "Escape" && setMode("view")}
        />
        <button type="submit" className="icon-btn" aria-label="Salvar nome">
          <Check size={14} />
        </button>
        <button
          type="button"
          className="icon-btn"
          aria-label="Cancelar"
          onClick={() => setMode("view")}
        >
          <X size={14} />
        </button>
      </form>
    );
  }

  if (mode === "confirm-delete") {
    return (
      <div className="group-head group-head--ask">
        <span>
          Remover o grupo {group.name}?{count > 0 && ` Os ${count} repos ficam sem grupo.`}
        </span>
        <span className="group-head__buttons">
          <button type="button" className="btn btn--small" onClick={() => setMode("view")}>
            Manter
          </button>
          <button
            type="button"
            className="btn btn--small btn--danger"
            onClick={() => run(api.deleteGroup(group.id))}
          >
            Remover
          </button>
        </span>
      </div>
    );
  }

  return (
    <div className="group-head">
      <h2 className="side__title">
        {group.name} · {count}
      </h2>
      <span className="group-head__actions">
        <button
          type="button"
          className="icon-btn"
          aria-label={`Renomear o grupo ${group.name}`}
          title="Renomear"
          onClick={() => {
            setName(group.name);
            setMode("rename");
          }}
        >
          <Pencil size={13} />
        </button>
        <button
          type="button"
          className="icon-btn icon-btn--danger"
          aria-label={`Remover o grupo ${group.name}`}
          title="Remover"
          onClick={() => setMode("confirm-delete")}
        >
          <Trash2 size={13} />
        </button>
      </span>
    </div>
  );
}
