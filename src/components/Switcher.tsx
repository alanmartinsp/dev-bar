import { useEffect, useRef, useState } from "react";
import { api } from "../api";
import { devRepos, switchTo, type DevRepos, type SwitchReport } from "../core";

type SwitcherProps = {
  onClose: () => void;
  onSwitched: (report: SwitchReport) => void;
};

/** Quantos repos da lista provisória têm atalho numérico. */
const MAX_DEV_REPOS = 3;

/**
 * Trocador provisório (T04/T07): campo de busca e a lista de `dev-repos.txt`,
 * com `1–3` disparando a troca quando a busca está vazia.
 * A busca e os recentes de verdade chegam no marco 3.
 */
export function Switcher({ onClose, onSwitched }: SwitcherProps) {
  const inputRef = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useState("");
  const [list, setList] = useState<DevRepos | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    inputRef.current?.focus();
    devRepos()
      .then(setList)
      .catch((err) => setError(String(err)));
  }, []);

  const repos = list?.repos.slice(0, MAX_DEV_REPOS) ?? [];

  const handleKey = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Escape") {
      e.preventDefault();
      onClose();
      return;
    }
    if (query === "" && /^[1-9]$/.test(e.key)) {
      const repo = repos[Number(e.key) - 1];
      if (!repo) return;
      e.preventDefault();
      switchTo(repo.path)
        .then(onSwitched)
        .catch((err) => setError(String(err)));
    }
  };

  return (
    <div className="switcher">
      <input
        ref={inputRef}
        className="switcher__search"
        placeholder="Buscar projeto…"
        aria-label="Buscar projeto"
        value={query}
        onChange={(e) => setQuery(e.target.value)}
        onKeyDown={handleKey}
      />
      {error && <p className="switcher__hint">{error}</p>}
      {list && repos.length === 0 && (
        <p className="switcher__hint">
          Nenhum repo de teste. Coloque um caminho por linha em <code>{list.file}</code>.
        </p>
      )}
      {repos.length > 0 && (
        <ol className="switcher__list">
          {repos.map((repo, i) => (
            <li key={repo.path} className="switcher__item">
              <kbd>{i + 1}</kbd>
              <span className="switcher__name">{repo.name}</span>
              <span className="switcher__path">{repo.path}</span>
            </li>
          ))}
        </ol>
      )}
      <button className="switcher__add" onClick={() => api.openManager("add")}>
        + Adicionar repositório
      </button>
    </div>
  );
}
