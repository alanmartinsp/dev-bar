import { useEffect, useMemo, useRef, useState } from "react";
import { api, errorText, type Project } from "../api";
import { openTerminal, switchRepo, switcherData, type SwitchReport } from "../core";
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
 * por `↑`/`↓`, `Enter` abre o selecionado e `Esc` fecha. Cada linha tem ações
 * rápidas: VS Code, terminal (`Ctrl+T`), página do repo (`Ctrl+O`) e fixar (`Ctrl+P`).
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
    const rest = projects.filter((p) => p.repo.id !== currentId && !recentIds.includes(p.repo.id));
    // Fixados aparecem sempre, mas sem repetir os que já estão nos recentes.
    const pinned = rest.filter((p) => p.repo.pinned);
    const others = rest.filter((p) => !p.repo.pinned);
    if (query.trim()) {
      const found = fuzzyFilter(projects, query, (p) => ({ name: p.repo.name, group: p.group }));
      return [{ title: "Resultados", items: found.slice(0, MAX_RESULTS) }];
    }
    // O projeto atual também aparece (no fim, para não mudar os números 1–4).
    const current = projects.filter((p) => p.repo.id === currentId);
    return [
      { title: "Recentes", items: recents },
      { title: "Fixados", items: pinned },
      { title: recents.length || pinned.length ? "Outros projetos" : "Projetos", items: others },
      { title: "Projeto atual", items: current },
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

  /** Fixa ou desafixa; a mudança vale também na tela de cadastro. */
  const togglePin = (project: Project | undefined) => {
    if (!project) return;
    const pinned = !project.repo.pinned;
    api
      .setPinned(project.repo.id, pinned)
      .then(() =>
        setProjects((list) =>
          list.map((p) =>
            p.repo.id === project.repo.id ? { ...p, repo: { ...p.repo, pinned } } : p,
          ),
        ),
      )
      .catch((e) => setError(errorText(e)));
  };

  /** Ações rápidas: abrem direto, sem trocar de projeto. */
  const openTerminalFor = (project: Project | undefined) => {
    if (!project) return;
    openTerminal(project.repo.path).catch((e) => setError(errorText(e)));
  };
  const openPageFor = (project: Project | undefined) => {
    if (!project?.repo.remote_url) return;
    api.openRepoPage(project.repo.id).catch((e) => setError(errorText(e)));
  };

  const handleKey = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.ctrlKey && !e.altKey) {
      const action = { p: togglePin, t: openTerminalFor, o: openPageFor }[e.key.toLowerCase()];
      if (action) {
        e.preventDefault();
        action(flat[active]);
        return;
      }
    }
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
                      {project.repo.id === currentId && (
                        <span className="switcher__current">atual</span>
                      )}
                      <span className={`switcher__status tone-${text.tone}`}>{text.short}</span>
                      <span className="quick" aria-label={`Ações de ${project.repo.name}`}>
                        <QuickButton
                          label="Abrir no VS Code"
                          hint="Enter"
                          onClick={() => open(project)}
                        >
                          &lt;/&gt;
                        </QuickButton>
                        <QuickButton
                          label="Abrir terminal na pasta"
                          hint="Ctrl+T"
                          onClick={() => openTerminalFor(project)}
                        >
                          &gt;_
                        </QuickButton>
                        <QuickButton
                          label={
                            project.repo.remote_url
                              ? "Abrir repositório no navegador"
                              : "Sem remoto origin"
                          }
                          hint="Ctrl+O"
                          disabled={!project.repo.remote_url}
                          onClick={() => openPageFor(project)}
                        >
                          ↗
                        </QuickButton>
                        <QuickButton
                          label={project.repo.pinned ? "Desafixar" : "Fixar"}
                          hint="Ctrl+P"
                          pressed={project.repo.pinned}
                          onClick={() => {
                            togglePin(project);
                            inputRef.current?.focus();
                          }}
                        >
                          {project.repo.pinned ? "★" : "☆"}
                        </QuickButton>
                      </span>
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

/** Botão de ação rápida de uma linha do trocador. */
function QuickButton({
  label,
  hint,
  disabled,
  pressed,
  onClick,
  children,
}: {
  label: string;
  hint: string;
  disabled?: boolean;
  pressed?: boolean;
  onClick: () => void;
  children: React.ReactNode;
}) {
  return (
    <button
      type="button"
      className="quick__btn"
      aria-label={label}
      aria-pressed={pressed}
      title={`${label} (${hint})`}
      disabled={disabled}
      tabIndex={-1}
      onClick={(e) => {
        e.stopPropagation();
        onClick();
      }}
    >
      {children}
    </button>
  );
}
