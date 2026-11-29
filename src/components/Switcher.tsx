import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import {
  AlertTriangle,
  ArrowDown,
  ArrowDownToLine,
  Check,
  CircleDot,
  Clock,
  Code2,
  Folder,
  FolderOpen,
  GitBranch,
  Pencil,
  Plus,
  RefreshCw,
  Search,
  Settings,
  SquareTerminal,
  Star,
  type LucideIcon,
} from "lucide-react";
import { api, errorText, type Project } from "../api";
import { openExplorer, openTerminal, switchRepo, switcherData, type SwitchReport } from "../core";
import { fuzzyFilter } from "../fuzzy";
import { pageOf, providerOf } from "../provider";
import { pullBlocker, statusText } from "../statusText";
import { ProviderIcon } from "./ProviderIcon";
import { useSyncProgress } from "../hooks/useSyncProgress";
import { editorLabel, useSettings } from "../hooks/useSettings";
import { avatarColors, initials } from "../avatar";
import { CATEGORY_LABEL, categoryOf, type HealthCategory } from "../health";
import "./switcher.css";

type SwitcherProps = {
  /** Filtro inicial (clique num número da pílula de saúde). */
  initialFilter?: HealthCategory | null;
  onClose: () => void;
  onSwitched: (report: SwitchReport) => void;
};

/** Quantos resultados de busca aparecem de uma vez. */
const MAX_RESULTS = 8;

type Section = { key: string; title: string; icon: LucideIcon; items: Project[] };

/** Ícone de cada filtro por estado (mesma ordem da pílula de saúde). */
const FILTER_ICONS: Record<HealthCategory, LucideIcon> = {
  ok: Check,
  atras: ArrowDown,
  alterado: Pencil,
  problema: AlertTriangle,
};

/**
 * Trocador de projetos (T19): busca aproximada por nome e grupo, navegação
 * por `↑`/`↓`, `Enter` abre o selecionado e `Esc` fecha. Cada linha tem ações
 * rápidas: pull (`Ctrl+U`), editor, terminal (`Ctrl+T`), Explorador de Arquivos
 * (`Ctrl+E`), página do repo (`Ctrl+O`) e fixar (`Ctrl+P`). O rodapé tem o "Sincronizar todos".
 */
export function Switcher({ initialFilter = null, onClose, onSwitched }: SwitcherProps) {
  const inputRef = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<HealthCategory | null>(initialFilter);
  const [bulk, setBulk] = useState<{ done: number; total: number } | null>(null);
  const [projects, setProjects] = useState<Project[]>([]);
  const [currentId, setCurrentId] = useState<number | null>(null);
  const [recentIds, setRecentIds] = useState<number[]>([]);
  const [selected, setSelected] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [pullingId, setPullingId] = useState<number | null>(null);
  const sync = useSyncProgress();
  const editor = editorLabel(useSettings().settings);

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

  const counts = useMemo(() => {
    const c: Record<HealthCategory, number> = { ok: 0, atras: 0, alterado: 0, problema: 0 };
    for (const p of projects) {
      const category = categoryOf(p.status);
      if (category) c[category] += 1;
    }
    return c;
  }, [projects]);

  const sections: Section[] = useMemo(() => {
    if (filter) {
      const inCategory = projects.filter((p) => categoryOf(p.status) === filter);
      const items = query.trim()
        ? fuzzyFilter(inCategory, query, (p) => ({ name: p.repo.name, group: p.group }))
        : inCategory;
      return [{ key: "filter", title: CATEGORY_LABEL[filter], icon: FILTER_ICONS[filter], items }];
    }
    if (query.trim()) {
      const found = fuzzyFilter(projects, query, (p) => ({ name: p.repo.name, group: p.group }));
      return [
        { key: "results", title: "Resultados", icon: Search, items: found.slice(0, MAX_RESULTS) },
      ];
    }
    const byId = new Map(projects.map((p) => [p.repo.id, p]));
    const recents = recentIds.flatMap((id) => byId.get(id) ?? []);
    const rest = projects.filter((p) => p.repo.id !== currentId && !recentIds.includes(p.repo.id));
    // Fixados aparecem sempre, mas sem repetir os que já estão nos recentes.
    const pinned = rest.filter((p) => p.repo.pinned);
    const others = rest.filter((p) => !p.repo.pinned);
    // O projeto atual também aparece (no fim, para não mudar os números 1–4).
    const current = projects.filter((p) => p.repo.id === currentId);
    return [
      { key: "recent", title: "Recentes", icon: Clock, items: recents },
      { key: "pinned", title: "Fixados", icon: Star, items: pinned },
      {
        key: "others",
        title: recents.length || pinned.length ? "Outros projetos" : "Projetos",
        icon: Folder,
        items: others,
      },
      { key: "current", title: "Projeto atual", icon: CircleDot, items: current },
    ];
  }, [projects, currentId, recentIds, query, filter]);

  const recents = query.trim() || filter ? [] : sections[0].items;
  /** Atrasados em que o pull é seguro (para o "Pull nos N"). */
  const pullable =
    filter === "atras" ? sections[0].items.filter((p) => !pullDisabledReason(p)) : [];
  const flat = sections.flatMap((s) => s.items);
  const active = Math.min(selected, Math.max(flat.length - 1, 0));
  const activeId = flat[active]?.repo.id;

  // Mantém o selecionado visível rolando só a lista (scrollIntoView também
  // rolaria a página e tiraria a busca do lugar).
  const listRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const list = listRef.current;
    const row = activeId === undefined ? null : document.getElementById(`sw-${activeId}`);
    if (!list || !row) return;
    // A lista é `position: relative`, então offsetTop já é relativo a ela.
    const top = row.offsetTop;
    if (top < list.scrollTop) list.scrollTop = Math.max(0, top - 24);
    else if (top + row.offsetHeight > list.scrollTop + list.clientHeight) {
      list.scrollTop = top + row.offsetHeight - list.clientHeight + 4;
    }
  }, [activeId]);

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
  const openExplorerFor = (project: Project | undefined) => {
    if (!project) return;
    openExplorer(project.repo.path).catch((e) => setError(errorText(e)));
  };
  /** Pull seguro (fast-forward); o núcleo confere de novo antes de executar. */
  const pullFor = (project: Project | undefined) => {
    if (!project || pullingId !== null) return;
    if (pullDisabledReason(project)) return;
    setPullingId(project.repo.id);
    setError(null);
    api
      .pullRepo(project.repo.id)
      .then(({ commits, status }) => {
        setProjects((list) =>
          list.map((p) => (p.repo.id === project.repo.id ? { ...p, status } : p)),
        );
        setNotice(
          commits === 0
            ? `${project.repo.name} já estava em dia.`
            : `${project.repo.name}: ${commits} ${commits === 1 ? "commit trazido" : "commits trazidos"} da ${project.repo.default_branch}.`,
        );
      })
      .catch((e) => setError(`${project.repo.name}: ${errorText(e)}`))
      .finally(() => setPullingId(null));
  };

  const syncAll = () => {
    setError(null);
    api.syncAll().catch((e) => setError(errorText(e)));
  };

  /** "Pull nos N": um pull seguro por vez em cada atrasado que permite. */
  const pullAll = async (targets: Project[]) => {
    if (bulk || targets.length === 0) return;
    setError(null);
    setNotice(null);
    let commits = 0;
    const failed: string[] = [];
    for (const [i, project] of targets.entries()) {
      setBulk({ done: i, total: targets.length });
      try {
        const result = await api.pullRepo(project.repo.id);
        commits += result.commits;
        setProjects((list) =>
          list.map((p) => (p.repo.id === project.repo.id ? { ...p, status: result.status } : p)),
        );
      } catch (e) {
        failed.push(`${project.repo.name}: ${errorText(e)}`);
      }
    }
    setBulk(null);
    const ok = targets.length - failed.length;
    setNotice(
      `${ok} ${ok === 1 ? "repo atualizado" : "repos atualizados"}, ${commits} commits trazidos.`,
    );
    if (failed.length) setError(failed.join("\n"));
  };

  const openPageFor = (project: Project | undefined) => {
    if (!project || !pageOf(project.repo)) return;
    api.openRepoPage(project.repo.id).catch((e) => setError(errorText(e)));
  };

  const handleKey = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.ctrlKey && !e.altKey) {
      const action = {
        p: togglePin,
        t: openTerminalFor,
        e: openExplorerFor,
        o: openPageFor,
        u: pullFor,
      }[e.key.toLowerCase()];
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
    <div className="sw">
      <label className="sw__search">
        <Search size={16} aria-hidden="true" />
        <input
          ref={inputRef}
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
        <span className="sw__count">
          {projects.length} {projects.length === 1 ? "projeto" : "projetos"}
        </span>
      </label>

      <div className="sw__filters" role="group" aria-label="Filtrar por estado">
        <button
          type="button"
          className="chip-f"
          aria-pressed={filter === null}
          onClick={() => {
            setFilter(null);
            setSelected(0);
            inputRef.current?.focus();
          }}
        >
          Todos {projects.length}
        </button>
        {(Object.keys(FILTER_ICONS) as HealthCategory[])
          .filter((c) => counts[c] > 0 || c === filter)
          .map((category) => {
            const Icon = FILTER_ICONS[category];
            return (
              <button
                key={category}
                type="button"
                className={`chip-f chip-f--${category}`}
                aria-pressed={filter === category}
                onClick={() => {
                  setFilter(filter === category ? null : category);
                  setSelected(0);
                  inputRef.current?.focus();
                }}
              >
                <Icon size={12} strokeWidth={2.4} aria-hidden="true" />
                {CATEGORY_LABEL[category]} {counts[category]}
              </button>
            );
          })}
        {filter === "atras" && pullable.length > 0 && (
          <button
            type="button"
            className="sw__bulk"
            disabled={!!bulk}
            title="Pull seguro (fast-forward) em cada atrasado limpo e na branch padrão"
            onClick={() => pullAll(pullable)}
          >
            <ArrowDownToLine size={13} aria-hidden="true" />
            {bulk ? `Atualizando ${bulk.done + 1}/${bulk.total}…` : `Pull nos ${pullable.length}`}
          </button>
        )}
      </div>

      {error && <p className="sw__hint sw__hint--error">{error}</p>}
      {notice && !error && <p className="sw__hint sw__hint--ok">{notice}</p>}
      {projects.length === 0 && !error && (
        <p className="sw__hint">Nenhum repositório cadastrado ainda.</p>
      )}
      {query.trim() && flat.length === 0 && (
        <p className="sw__hint">Nenhum projeto encontrado para “{query}”.</p>
      )}

      <div id="switcher-list" role="listbox" className="sw__sections" ref={listRef}>
        {sections
          .filter((s) => s.items.length > 0)
          .map((section) => (
            <section key={section.key}>
              {section.key !== "filter" && (
                <h2 className="sw__title">
                  <section.icon size={12} aria-hidden="true" />
                  {section.title}
                </h2>
              )}
              <ul className="sw__list">
                {section.items.map((project) => {
                  index += 1;
                  const i = index;
                  return (
                    <ProjectRow
                      key={project.repo.id}
                      project={project}
                      shortcut={section.key === "recent" ? i + 1 : null}
                      current={project.repo.id === currentId}
                      selected={i === active}
                      onHover={() => setSelected(i)}
                      onOpen={() => open(project)}
                      editor={editor}
                      onTerminal={() => openTerminalFor(project)}
                      onExplorer={() => openExplorerFor(project)}
                      onPull={() => pullFor(project)}
                      pulling={pullingId === project.repo.id}
                      onPage={() => openPageFor(project)}
                      onPin={() => {
                        togglePin(project);
                        inputRef.current?.focus();
                      }}
                    />
                  );
                })}
              </ul>
            </section>
          ))}
      </div>

      <footer className="sw__footer">
        <span className="sw__keys">
          <kbd>↑↓</kbd> navegar <kbd>Enter</kbd> abrir <kbd>Esc</kbd> fechar
        </span>
        <span className="sw__actions">
          <button
            type="button"
            className="sw__action"
            disabled={!!sync}
            aria-label="Sincronizar todos"
            title="Sincronizar todos: fetch em todos e pull só nos repos limpos na branch padrão"
            onClick={syncAll}
          >
            <RefreshCw size={14} className={sync ? "spin" : undefined} aria-hidden="true" />
            {sync && `${sync.done}/${sync.total}`}
          </button>
          <button
            type="button"
            className="sw__action"
            aria-label="Abrir o dev-bar (repositórios e configurações)"
            title="Abrir o dev-bar"
            onClick={() => api.openManager("repos")}
          >
            <Settings size={14} aria-hidden="true" />
          </button>
          <button
            type="button"
            className="sw__action sw__action--primary"
            aria-label="Adicionar repositório"
            title="Adicionar repositório"
            onClick={() => api.openManager("add")}
          >
            <Plus size={15} aria-hidden="true" />
          </button>
        </span>
      </footer>
    </div>
  );
}

/** Motivo para o Pull estar indisponível na linha, ou `null` se é seguro tentar. */
function pullDisabledReason(project: Project): string | null {
  return pullBlocker(project.status, project.repo.default_branch);
}

type ProjectRowProps = {
  project: Project;
  /** Número do recente (`1–4`), quando a linha é um recente. */
  shortcut: number | null;
  current: boolean;
  selected: boolean;
  onHover: () => void;
  onOpen: () => void;
  /** Nome do editor configurado. */
  editor: string;
  onTerminal: () => void;
  onExplorer: () => void;
  onPull: () => void;
  pulling: boolean;
  onPage: () => void;
  onPin: () => void;
};

function ProjectRow({
  project,
  shortcut,
  current,
  selected,
  onHover,
  onOpen,
  editor,
  onTerminal,
  onExplorer,
  onPull,
  pulling,
  onPage,
  onPin,
}: ProjectRowProps) {
  const { repo, status, group } = project;
  const text = statusText(status, repo.default_branch);
  const colors = avatarColors(repo.name);
  const page = pageOf(repo);
  const pullReason = pullDisabledReason(project);
  const behind = status?.state === "atras" && !pullReason;

  return (
    <li
      id={`sw-${repo.id}`}
      role="option"
      aria-selected={selected}
      className="row"
      onMouseEnter={onHover}
      onClick={onOpen}
    >
      <span className="row__avatar" style={{ background: colors.bg, color: colors.fg }}>
        {initials(repo.name)}
        {shortcut !== null && <kbd className="row__key">{shortcut}</kbd>}
      </span>

      <span className="row__main">
        <span className="row__name">
          {repo.name}
          {current && <span className="row__current">atual</span>}
          {repo.pinned && <Star className="row__pinned" size={12} aria-label="fixado" />}
        </span>
        <span className="row__meta">
          <GitBranch size={11} aria-hidden="true" />
          {status?.branch ?? "—"}
          {group && <span className="row__group">· {group}</span>}
        </span>
      </span>

      <span className={`row__status tone-${text.tone}`} title={status?.error ?? text.long}>
        {text.short}
      </span>

      <span className="row__actions">
        <IconButton
          label={
            pulling
              ? "Atualizando…"
              : pullReason
                ? `Pull indisponível: ${pullReason}`
                : `Pull da origin/${repo.default_branch}`
          }
          hint="Ctrl+U"
          disabled={!!pullReason || pulling}
          hot={behind}
          onClick={onPull}
        >
          <ArrowDownToLine size={14} className={pulling ? "pulse" : undefined} />
        </IconButton>
        <IconButton label={`Abrir no ${editor}`} hint="Enter" onClick={onOpen}>
          <Code2 size={14} />
        </IconButton>
        <IconButton label="Abrir terminal na pasta" hint="Ctrl+T" onClick={onTerminal}>
          <SquareTerminal size={14} />
        </IconButton>
        <IconButton label="Abrir no Explorador de Arquivos" hint="Ctrl+E" onClick={onExplorer}>
          <FolderOpen size={14} />
        </IconButton>
        <IconButton
          label={page ? "Abrir repositório no navegador" : "Sem link da página"}
          hint="Ctrl+O"
          disabled={!page}
          onClick={onPage}
        >
          <ProviderIcon provider={providerOf(repo)} size={14} />
        </IconButton>
        <IconButton
          label={repo.pinned ? "Desafixar" : "Fixar"}
          hint="Ctrl+P"
          pressed={repo.pinned}
          onClick={onPin}
        >
          <Star size={14} fill={repo.pinned ? "currentColor" : "none"} />
        </IconButton>
      </span>
    </li>
  );
}

function IconButton({
  label,
  hint,
  disabled,
  pressed,
  hot,
  onClick,
  children,
}: {
  label: string;
  hint: string;
  disabled?: boolean;
  pressed?: boolean;
  /** Destaque de "atenção" (ex.: pull disponível num repo atrasado). */
  hot?: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      className={hot ? "icon icon--hot" : "icon"}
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
