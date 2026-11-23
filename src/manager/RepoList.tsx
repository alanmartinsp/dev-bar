import type { Group, Repo } from "../api";

type RepoListProps = {
  repos: Repo[];
  groups: Group[];
  selectedId: number | null;
  onSelect: (repo: Repo) => void;
};

/** Lista de repos agrupada, na ordem dos grupos, com "Sem grupo" no fim. */
export function RepoList({ repos, groups, selectedId, onSelect }: RepoListProps) {
  const sections = [
    ...groups.map((g) => ({
      key: `g${g.id}`,
      title: g.name,
      items: repos.filter((r) => r.group_id === g.id),
    })),
    { key: "none", title: "Sem grupo", items: repos.filter((r) => r.group_id === null) },
  ].filter((s) => s.items.length > 0);

  return (
    <div className="repo-list">
      {sections.map((section) => (
        <section key={section.key} className="repo-list__group">
          <h2 className="repo-list__title">
            {section.title} · {section.items.length}
          </h2>
          <ul>
            {section.items.map((repo) => (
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
        </section>
      ))}
    </div>
  );
}

/** `C:\Users\alan\repos\crm-api` → `…\repos\crm-api`. */
function shortPath(path: string) {
  const parts = path.split(/[\\/]/).filter(Boolean);
  return parts.length > 2 ? `…\\${parts.slice(-2).join("\\")}` : path;
}
