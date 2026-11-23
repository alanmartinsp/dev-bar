import { useCallback, useEffect, useRef, useState } from "react";
import { api, errorText, onEvent, REPOS_CHANGED, type Group, type Repo } from "../api";
import { RepoList } from "./RepoList";
import { RepoForm, type FormTarget } from "./RepoForm";
import { SettingsPanel } from "./SettingsPanel";
import "./manager.css";

type Tab = "repos" | "settings";

/** Janela "Cadastro e configurações". */
export default function ManagerApp() {
  const params = new URLSearchParams(window.location.search);
  const [tab, setTab] = useState<Tab>(params.get("tab") === "settings" ? "settings" : "repos");
  const [repos, setRepos] = useState<Repo[]>([]);
  const [groups, setGroups] = useState<Group[]>([]);
  const [target, setTarget] = useState<FormTarget | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [picking, setPicking] = useState(false);

  const reload = useCallback(() => {
    Promise.all([api.listRepos(), api.listGroups()])
      .then(([r, g]) => {
        setRepos(r);
        setGroups(g);
      })
      .catch((e) => setError(errorText(e)));
  }, []);

  useEffect(() => {
    reload();
    return onEvent(REPOS_CHANGED, reload);
  }, [reload]);

  const addRepo = useCallback(async () => {
    setError(null);
    setPicking(true);
    try {
      const folder = await api.pickFolder();
      if (!folder) return;
      const info = await api.inspectFolder(folder);
      setTarget({ kind: "new", info });
    } catch (e) {
      setError(errorText(e));
    } finally {
      setPicking(false);
    }
  }, []);

  // Aberta por "Adicionar repositório": vai direto para o seletor de pasta.
  // A ref evita abrir o seletor duas vezes (o StrictMode repete efeitos em dev).
  const autoPicked = useRef(false);
  useEffect(() => {
    if (autoPicked.current || params.get("tab") !== "add") return;
    autoPicked.current = true;
    addRepo();
    // Só na abertura da janela.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <div className="mgr">
      <header className="mgr__header">
        <span className="mgr__logo" aria-hidden="true" />
        <h1>dev-bar</h1>
        <nav className="mgr__tabs" role="tablist">
          <button role="tab" aria-selected={tab === "repos"} onClick={() => setTab("repos")}>
            Repositórios <span className="mgr__count">{repos.length}</span>
          </button>
          <button role="tab" aria-selected={tab === "settings"} onClick={() => setTab("settings")}>
            Configurações
          </button>
        </nav>
      </header>

      {tab === "repos" ? (
        <main className="mgr__body">
          <aside className="mgr__side">
            <button className="mgr__add" onClick={addRepo} disabled={picking}>
              + Adicionar repositório
            </button>
            <RepoList
              repos={repos}
              groups={groups}
              selectedId={target?.kind === "edit" ? target.repo.id : null}
              onSelect={(repo) => setTarget({ kind: "edit", repo })}
              onError={setError}
            />
          </aside>
          <section className="mgr__main">
            {error && (
              <p className="mgr__error" role="alert">
                {error}
              </p>
            )}
            {target ? (
              <RepoForm
                key={target.kind === "edit" ? `edit-${target.repo.id}` : `new-${target.info.path}`}
                target={target}
                groups={groups}
                onDone={(repo) => setTarget(repo ? { kind: "edit", repo } : null)}
              />
            ) : (
              <div className="mgr__empty">
                <p>
                  {repos.length === 0
                    ? "Nenhum repositório cadastrado ainda."
                    : "Escolha um repositório na lista para editar."}
                </p>
                <button className="btn btn--primary" onClick={addRepo} disabled={picking}>
                  Adicionar repositório
                </button>
              </div>
            )}
          </section>
        </main>
      ) : (
        <main className="mgr__body mgr__body--single">
          <SettingsPanel />
        </main>
      )}
    </div>
  );
}
