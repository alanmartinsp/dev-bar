import { useEffect, useMemo, useRef, useState } from "react";
import { api, errorText, type Project } from "../api";
import { switchRepo, switcherData, type SwitchReport } from "../core";
import { fuzzyFilter } from "../fuzzy";
import { statusText } from "../statusText";

type SwitcherProps = {
  onClose: () => void;
  onSwitched: (report: SwitchReport) => void;
};

/** Quantos resultados de busca aparecem de uma vez. */
const MAX_RESULTS = 8;

type Section = { title: string; items: Project[] };

/**
 * Trocador de projetos (T19): busca aproximada por nome e grupo, navegação
 * por `↑`/`↓`, `Enter` abre o selecionado e `Esc` fecha.
 */
export function Switcher({ onClose, onSwitched }: SwitcherProps) {
  const inputRef = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useState("");
  const [projects, setProjects] = useState<Project[]>([]);
  const [currentId, setCurrentId] = useState<number | null>(null);
  const [recentIds, setRecentIds] = useState<number[]>([]);
  const [selected, setSelected] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    inputRef.current?.focus();
    switcherData()
      .then((data) => {
        setProjects(data.projects);
        setCurrentId(data.current_id);
        setRecentIds(data.recent_ids);
      })
      .catch((e) => setError(errorText(e)));
  }, []);

  const sections: Section[] = useMemo(() => {
    const byId = new Map(projects.map((p) => [p.repo.id, p]));
    const recents = recentIds.flatMap((id) => byId.get(id) ?? []);
    const others = projects.filter(
      (p) => p.repo.id !== currentId && !recentIds.includes(p.repo.id),
    );
    if (query.trim()) {
      const found = fuzzyFilter(projects, query, (p) => ({ name: p.repo.name, group: p.group }));
      return [{ title: "Resultados", items: found.slice(0, MAX_RESULTS) }];
    }
    return [
      { title: "Recentes", items: recents },
      { title: recents.length ? "Outros projetos" : "Projetos", items: others },
    ];
  }, [projects, currentId, recentIds, query]);

  const recents = query.trim() ? [] : sections[0].items;

  const flat = sections.flatMap((s) => s.items);
  const active = Math.min(selected, Math.max(flat.length - 1, 0));

  const open = (project: Project | undefined) => {
    if (!project || busy) return;
    setBusy(true);
    switchRepo(project.repo.id)
      .then(onSwitched)
      .catch((e) => setError(errorText(e)))
      .finally(() => setBusy(false));
  };

  const handleKey = (e: React.KeyboardEvent<HTMLInputElement>) => {
    // Com a busca vazia, `1–4` abrem os recentes direto; com texto, são digitados.
    if (query === "" && /^[1-4]$/.test(e.key)) {
      const recent = recents[Number(e.key) - 1];
      if (recent) {
        e.preventDefault();
        open(recent);
      }
      return;
    }
    switch (e.key) {
      case "Escape":
        e.preventDefault();
        onClose();
        break;
      case "ArrowDown":
        e.preventDefault();
        setSelected((i) => Math.min(i + 1, flat.length - 1));
        break;
      case "ArrowUp":
        e.preventDefault();
        setSelected((i) => Math.max(i - 1, 0));
        break;
      case "Enter":
        e.preventDefault();
        open(flat[active]);
        break;
    }
  };

  let index = -1;
  return (
    <div className="switcher">
      <input
        ref={inputRef}
        className="switcher__search"
        placeholder="Buscar projeto ou grupo…"
        aria-label="Buscar projeto"
        aria-controls="switcher-list"
        aria-activedescendant={flat[active] ? `sw-${flat[active].repo.id}` : undefined}
        value={query}
        onChange={(e) => {
          setQuery(e.target.value);
          setSelected(0);
        }}
        onKeyDown={handleKey}
      />
      {error && <p className="switcher__hint switcher__hint--error">{error}</p>}
      {projects.length === 0 && !error && (
        <p className="switcher__hint">Nenhum repositório cadastrado ainda.</p>
      )}
      {query.trim() && flat.length === 0 && (
        <p className="switcher__hint">Nenhum projeto encontrado para “{query}”.</p>
      )}

      <div id="switcher-list" role="listbox" className="switcher__sections">
        {sections
          .filter((s) => s.items.length > 0)
          .map((section) => (
            <section key={section.title}>
              <h2 className="switcher__title">{section.title}</h2>
              <ul className="switcher__list">
                {section.items.map((project) => {
                  index += 1;
                  const i = index;
                  const text = statusText(project.status, project.repo.default_branch);
                  return (
                    <li
                      key={project.repo.id}
                      id={`sw-${project.repo.id}`}
                      role="option"
                      aria-selected={i === active}
                      className="switcher__item"
                      onMouseEnter={() => setSelected(i)}
                      onClick={() => open(project)}
                    >
                      {section.title === "Recentes" && <kbd>{i + 1}</kbd>}
                      <span className="switcher__name">{project.repo.name}</span>
                      <span className="switcher__group">{project.group ?? ""}</span>
                      <span className={`switcher__status tone-${text.tone}`}>{text.short}</span>
                    </li>
                  );
                })}
              </ul>
            </section>
          ))}
      </div>

      <button className="switcher__add" onClick={() => api.openManager("add")}>
        + Adicionar repositório
      </button>
    </div>
  );
}
