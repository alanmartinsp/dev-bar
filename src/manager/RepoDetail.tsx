import { useState } from "react";
import {
  AlertTriangle,
  Code2,
  ExternalLink,
  FolderOpen,
  Github,
  GitBranch,
  SquareTerminal,
  Trash2,
} from "lucide-react";
import { api, errorText, type Group, type Repo, type StoredStatus } from "../api";
import { openEditor, openExplorer, openTerminal } from "../core";
import { editorLabel, useSettings } from "../hooks/useSettings";
import { statusText, timeAgo } from "../statusText";
import { BranchField, CommandsEditor, GroupField, RepoAvatar } from "./repoFields";
import { useRepoDraft } from "./useRepoDraft";

type RepoDetailProps = {
  repo: Repo;
  status: StoredStatus | null;
  groups: Group[];
  onSaved: (repo: Repo) => void;
  onRemoved: () => void;
};

/** Painel da direita: resumo, ações rápidas e edição do repo selecionado. */
export function RepoDetail({ repo, status, groups, onSaved, onRemoved }: RepoDetailProps) {
  const draft = useRepoDraft({ kind: "edit", repo }, onSaved);
  const { input, set } = draft;
  const [confirmDelete, setConfirmDelete] = useState(false);
  const text = statusText(status, repo.default_branch);
  const PageIcon = repo.remote_url?.includes("github.com") ? Github : ExternalLink;
  const editor = editorLabel(useSettings().settings);

  const act = (action: Promise<unknown>) => action.catch((e) => draft.setError(errorText(e)));

  const remove = () =>
    api
      .deleteRepo(repo.id)
      .then(onRemoved)
      .catch((e) => draft.setError(errorText(e)));

  return (
    <form
      className="detail"
      onSubmit={(e) => {
        e.preventDefault();
        draft.save();
      }}
    >
      <header className="detail__head">
        <RepoAvatar name={input.name || repo.name} size={52} />
        <div className="detail__title">
          <h1>{input.name || "—"}</h1>
          <span className="mono hint">{repo.path}</span>
        </div>
        <div className="detail__actions">
          <button
            type="button"
            className="btn"
            disabled={repo.missing}
            onClick={() => act(openEditor(repo.path))}
          >
            <Code2 size={15} aria-hidden="true" />
            {editor}
          </button>
          <button
            type="button"
            className="btn"
            disabled={repo.missing}
            onClick={() => act(openTerminal(repo.path))}
          >
            <SquareTerminal size={15} aria-hidden="true" />
            Terminal
          </button>
          <button
            type="button"
            className="btn"
            disabled={repo.missing}
            title="Abrir no Explorador de Arquivos"
            onClick={() => act(openExplorer(repo.path))}
          >
            <FolderOpen size={15} aria-hidden="true" />
            Pasta
          </button>
          <button
            type="button"
            className="btn"
            disabled={!repo.remote_url}
            title={repo.remote_url ? undefined : "Repo sem remoto"}
            onClick={() => act(api.openRepoPage(repo.id))}
          >
            <PageIcon size={15} aria-hidden="true" />
            Página do repo
          </button>
        </div>
      </header>

      {repo.missing && (
        <p className="banner banner--warn" role="status">
          <AlertTriangle size={15} aria-hidden="true" />A pasta deste repositório não existe mais.
          Ele continua cadastrado até você remover.
        </p>
      )}

      <div className="stats">
        <div className="stat">
          <span className="hint">Estado</span>
          <strong className={`tone--${text.tone}`} title={text.long}>
            {text.long}
          </strong>
        </div>
        <div className="stat">
          <span className="hint">Branch atual</span>
          <strong className="mono">
            <GitBranch size={14} aria-hidden="true" />
            {status?.branch ?? "—"}
          </strong>
        </div>
        <div className="stat">
          <span className="hint">Atrás da {repo.default_branch}</span>
          <strong className={status && status.behind > 0 ? "tone--warn" : undefined}>
            {status ? `${status.behind} commit${status.behind === 1 ? "" : "s"}` : "—"}
          </strong>
        </div>
        <div className="stat">
          <span className="hint">Último fetch</span>
          <strong>{timeAgo(status?.fetched_at)}</strong>
        </div>
      </div>

      <div className="cards-2">
        <section className="card">
          <h3>Identificação</h3>
          <label className="field">
            <span className="field__label">Nome</span>
            <input
              className="input"
              value={input.name}
              required
              onChange={(e) => set("name", e.target.value)}
            />
          </label>
          <GroupField
            value={input.group_id}
            groups={groups}
            onChange={(id) => set("group_id", id)}
            onError={draft.setError}
          />
          <label className="switch-row">
            <span>
              <span className="switch-row__title">Fixar no trocador</span>
              <span className="hint">Aparece em “Fixados” mesmo sem uso recente.</span>
            </span>
            <input
              type="checkbox"
              role="switch"
              className="switch"
              checked={input.pinned}
              onChange={(e) => set("pinned", e.target.checked)}
            />
          </label>
        </section>

        <section className="card">
          <h3>Git</h3>
          <BranchField
            key={repo.id}
            value={input.default_branch}
            onChange={(b) => set("default_branch", b)}
            hint="O estado “atrás” e o pull comparam sempre com ela."
          />
          <div className="field">
            <span className="field__label">Remoto (origin)</span>
            <span className="input input--static mono">{repo.remote_url ?? "sem remoto"}</span>
          </div>
        </section>
      </div>

      <section className="card">
        <div className="card__head">
          <h3>Comandos ao abrir</h3>
          <span className="hint">
            Opcional · rodam em ordem no Windows Terminal ao trocar para o projeto
          </span>
        </div>
        <CommandsEditor commands={draft.commands} onChange={draft.setCommands} />
      </section>

      {draft.error && (
        <p className="banner banner--error" role="alert">
          {draft.error}
        </p>
      )}

      {confirmDelete && (
        <div className="banner banner--confirm" role="alertdialog" aria-label="Confirmar remoção">
          <p>
            Remover <strong>{repo.name}</strong> do dev-bar? Só o cadastro é apagado: a pasta{" "}
            <code>{repo.path}</code> continua no disco.
          </p>
          <div className="banner__actions">
            <button type="button" className="btn" onClick={() => setConfirmDelete(false)}>
              Manter
            </button>
            <button type="button" className="btn btn--danger-solid" onClick={remove}>
              Remover cadastro
            </button>
          </div>
        </div>
      )}

      <footer className="detail__foot">
        {!confirmDelete && (
          <button
            type="button"
            className="btn btn--ghost-danger"
            onClick={() => setConfirmDelete(true)}
          >
            <Trash2 size={15} aria-hidden="true" />
            Remover do dev-bar
          </button>
        )}
        <span className="spacer" />
        {draft.dirty && <span className="hint">Alterações não salvas</span>}
        <button type="button" className="btn" disabled={!draft.dirty} onClick={draft.discard}>
          Descartar
        </button>
        <button type="submit" className="btn btn--primary" disabled={!draft.dirty || draft.saving}>
          Salvar
        </button>
      </footer>
    </form>
  );
}
