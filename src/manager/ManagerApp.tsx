import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { Check, FolderGit2, RefreshCw, Settings } from "lucide-react";
import {
  api,
  errorText,
  onEvent,
  REPOS_CHANGED,
  type FolderInfo,
  type Group,
  type Repo,
} from "../api";
import { lastFetch, useStatuses } from "../hooks/useStatuses";
import { useUpdate } from "../hooks/useUpdate";
import { useSyncProgress } from "../hooks/useSyncProgress";
import { timeAgo } from "../statusText";
import { AddRepo } from "./AddRepo";
import { RepoDetail } from "./RepoDetail";
import { RepoList } from "./RepoList";
import { SettingsPanel } from "./SettingsPanel";
import { UpdateNotice } from "./UpdateNotice";
import "./manager.css";

type Tab = "repos" | "settings";

/** Janela "Cadastro e configurações". */
export default function ManagerApp() {
  const params = new URLSearchParams(window.location.search);
  const [tab, setTab] = useState<Tab>(params.get("tab") === "settings" ? "settings" : "repos");
  const [repos, setRepos] = useState<Repo[]>([]);
  const [groups, setGroups] = useState<Group[]>([]);
  const [selectedId, setSelectedId] = useState<number | null>(null);
  /** Pasta validada esperando cadastro: mostra a página "Adicionar". */
  const [adding, setAdding] = useState<FolderInfo | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [picking, setPicking] = useState(false);
  const [dragging, setDragging] = useState(false);
  const statusList = useStatuses();
  const sync = useSyncProgress();
  const update = useUpdate();

  const statuses = useMemo(() => new Map(statusList.map((s) => [s.repo_id, s])), [statusList]);
  const fetchedAt = lastFetch(statusList);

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

  // Sempre há um repo aberto à direita: o escolhido ou o primeiro da lista.
  const selected = repos.find((r) => r.id === selectedId) ?? repos[0] ?? null;

  const inspect = useCallback(async (folder: string) => {
    setError(null);
    try {
      const info = await api.inspectFolder(folder);
      setAdding(info);
      setTab("repos");
    } catch (e) {
      setError(errorText(e));
    }
  }, []);

  const pick = useCallback(async () => {
    setPicking(true);
    try {
      const folder = await api.pickFolder();
      if (folder) await inspect(folder);
    } catch (e) {
      setError(errorText(e));
    } finally {
      setPicking(false);
    }
  }, [inspect]);

  // Soltar uma pasta na janela também cadastra.
  useEffect(() => {
    const unlisten = getCurrentWebview().onDragDropEvent((event) => {
      const { type } = event.payload;
      if (type === "enter" || type === "over") setDragging(true);
      else setDragging(false);
      if (type === "drop" && event.payload.paths.length > 0) inspect(event.payload.paths[0]);
    });
    return () => {
      unlisten.then((off) => off());
    };
  }, [inspect]);

  // Aberta por "Adicionar repositório": vai direto para o seletor de pasta.
  // A ref evita abrir o seletor duas vezes (o StrictMode repete efeitos em dev).
  const autoPicked = useRef(false);
  useEffect(() => {
    if (autoPicked.current || params.get("tab") !== "add") return;
    autoPicked.current = true;
    pick();
    // Só na abertura da janela.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  let body;
  if (tab === "settings") {
    body = <SettingsPanel update={update} />;
  } else if (adding) {
    body = (
      <AddRepo
        key={adding.path}
        info={adding}
        groups={groups}
        picking={picking}
        dragging={dragging}
        onPickAgain={pick}
        onCancel={() => setAdding(null)}
        onAdded={(repo) => {
          setAdding(null);
          setSelectedId(repo.id);
        }}
      />
    );
  } else {
    body = (
      <div className="repos">
        <RepoList
          repos={repos}
          groups={groups}
          statuses={statuses}
          selectedId={selected?.id ?? null}
          picking={picking}
          onSelect={(repo) => setSelectedId(repo.id)}
          onAdd={pick}
          onError={setError}
        />
        <main className="repos__main">
          {selected ? (
            <RepoDetail
              key={selected.id}
              repo={selected}
              status={statuses.get(selected.id) ?? null}
              groups={groups}
              syncingAll={!!sync}
              onSaved={(repo) => setSelectedId(repo.id)}
              onRemoved={() => setSelectedId(null)}
            />
          ) : (
            <div className="repos__empty">
              <h1>Nenhum repositório ainda</h1>
              <p className="hint">Escolha uma pasta ou arraste uma para esta janela.</p>
              <button type="button" className="btn btn--primary" onClick={pick} disabled={picking}>
                Adicionar repositório
              </button>
            </div>
          )}
        </main>
      </div>
    );
  }

  return (
    <div className={`mgr ${dragging && !adding ? "mgr--drop" : ""}`}>
      <header className="topbar">
        <nav className="tabs" role="tablist">
          <button
            type="button"
            role="tab"
            aria-selected={tab === "repos"}
            onClick={() => setTab("repos")}
          >
            <FolderGit2 size={15} aria-hidden="true" />
            Repositórios <span className="tabs__count">{repos.length}</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === "settings"}
            onClick={() => setTab("settings")}
          >
            <Settings size={15} aria-hidden="true" />
            Configurações
          </button>
        </nav>
        <span className="spacer" />
        {tab === "repos" ? (
          <>
            {repos.length > 0 && <span className="hint">Último fetch {timeAgo(fetchedAt)}</span>}
            <button
              type="button"
              className="btn"
              disabled={!!sync || repos.length === 0}
              title="Fetch em todos e pull só nos repos limpos na branch padrão"
              onClick={() => api.syncAll().catch((e) => setError(errorText(e)))}
            >
              <RefreshCw size={15} className={sync ? "spin" : undefined} aria-hidden="true" />
              {sync ? `Sincronizando ${sync.done}/${sync.total}` : "Sincronizar todos"}
            </button>
          </>
        ) : (
          <span className="hint saved">
            <Check size={14} strokeWidth={2.6} aria-hidden="true" />
            Salvo automaticamente
          </span>
        )}
      </header>

      {update && <UpdateNotice status={update} />}

      {error && (
        <p className="banner banner--error banner--top" role="alert">
          {error}
          <button type="button" className="banner__close" onClick={() => setError(null)}>
            Fechar
          </button>
        </p>
      )}

      <div className="mgr__body">{body}</div>
    </div>
  );
}
