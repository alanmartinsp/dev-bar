import { useEffect, useState } from "react";
import { api, errorText, type FolderInfo, type Group, type Repo, type RepoInput } from "../api";

/** O formulário edita um repo existente ou cadastra uma pasta recém-validada. */
export type FormTarget = { kind: "new"; info: FolderInfo } | { kind: "edit"; repo: Repo };

type RepoFormProps = {
  target: FormTarget;
  groups: Group[];
  /** Chamado ao salvar (com o repo salvo) ou cancelar (`null`). */
  onDone: (repo: Repo | null) => void;
};

const BRANCHES = ["main", "master"];

/** Valor da opção "Novo grupo…" no seletor de grupo. */
const NEW_GROUP = "__new__";

function initialInput(target: FormTarget): RepoInput {
  if (target.kind === "edit") {
    const { id: _id, created_at: _created, missing: _missing, ...input } = target.repo;
    return input;
  }
  const { info } = target;
  return {
    name: info.name,
    path: info.path,
    remote_url: info.remote_url,
    group_id: null,
    default_branch: info.default_branch ?? "main",
    pinned: false,
  };
}

export function RepoForm({ target, groups, onDone }: RepoFormProps) {
  const [input, setInput] = useState<RepoInput>(() => initialInput(target));
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);
  /** Nome do grupo sendo criado; `null` quando o campo de grupo mostra a lista. */
  const [newGroup, setNewGroup] = useState<string | null>(null);
  /** Comandos rodados no terminal ao trocar para o repo (T33). */
  const [commands, setCommands] = useState<string[]>([]);
  const [newCommand, setNewCommand] = useState("");

  const editId = target.kind === "edit" ? target.repo.id : null;
  useEffect(() => {
    if (editId === null) return;
    api
      .getRepoCommands(editId)
      .then(setCommands)
      .catch((e) => setError(errorText(e)));
  }, [editId]);

  const addCommand = () => {
    if (!newCommand.trim()) return;
    setCommands((list) => [...list, newCommand.trim()]);
    setNewCommand("");
  };
  const moveCommand = (i: number, delta: number) =>
    setCommands((list) => {
      const next = [...list];
      const j = i + delta;
      if (j < 0 || j >= next.length) return list;
      [next[i], next[j]] = [next[j], next[i]];
      return next;
    });

  const createGroup = async () => {
    if (!newGroup?.trim()) return;
    try {
      const group = await api.createGroup(newGroup);
      set("group_id", group.id);
      setNewGroup(null);
    } catch (err) {
      setError(errorText(err));
    }
  };

  const remove = async () => {
    if (target.kind !== "edit") return;
    setError(null);
    try {
      await api.deleteRepo(target.repo.id);
      onDone(null);
    } catch (err) {
      setError(errorText(err));
    }
  };

  const detected = target.kind === "new" ? target.info.default_branch : null;
  const branchOptions = Array.from(new Set([...BRANCHES, input.default_branch]));
  const set = <K extends keyof RepoInput>(key: K, value: RepoInput[K]) =>
    setInput((prev) => ({ ...prev, [key]: value }));

  const save = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    setError(null);
    try {
      const saved =
        target.kind === "edit"
          ? await api.updateRepo(target.repo.id, input)
          : await api.createRepo(input);
      await api.setRepoCommands(saved.id, commands);
      onDone(saved);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <form className="repo-form" onSubmit={save}>
      <p className="repo-form__kicker">{target.kind === "new" ? "Novo cadastro" : "Editando"}</p>
      <h2 className="repo-form__title">{input.name || "—"}</h2>

      {target.kind === "edit" && target.repo.missing && (
        <p className="mgr__warn" role="status">
          ⚠ A pasta deste repositório não existe mais. Ele continua cadastrado até você remover.
        </p>
      )}

      <label className="field">
        <span className="field__label">Pasta do repositório</span>
        <input className="field__input field__input--mono" value={input.path} readOnly />
      </label>
      <div className="repo-form__chips">
        {target.kind === "new" && <span className="chip chip--ok">✓ repositório git</span>}
        <span className="chip">origin: {input.remote_url ?? "sem remoto"}</span>
        {detected && <span className="chip">branch padrão detectada: {detected}</span>}
      </div>

      <div className="repo-form__row">
        <label className="field">
          <span className="field__label">Nome de exibição</span>
          <input
            className="field__input field__input--mono"
            value={input.name}
            onChange={(e) => set("name", e.target.value)}
            required
          />
        </label>
        <div className="field">
          <label className="field__label" htmlFor="repo-group">
            Grupo
          </label>
          {newGroup === null ? (
            <select
              id="repo-group"
              className="field__input"
              value={input.group_id ?? ""}
              onChange={(e) => {
                if (e.target.value === NEW_GROUP) setNewGroup("");
                else set("group_id", e.target.value ? Number(e.target.value) : null);
              }}
            >
              <option value="">Sem grupo</option>
              {groups.map((g) => (
                <option key={g.id} value={g.id}>
                  {g.name}
                </option>
              ))}
              <option value={NEW_GROUP}>Novo grupo…</option>
            </select>
          ) : (
            <div className="new-group">
              <input
                id="repo-group"
                className="field__input"
                placeholder="Nome do grupo"
                value={newGroup}
                autoFocus
                onChange={(e) => setNewGroup(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    createGroup();
                  } else if (e.key === "Escape") {
                    setNewGroup(null);
                  }
                }}
              />
              <button type="button" className="btn btn--small btn--primary" onClick={createGroup}>
                Criar
              </button>
            </div>
          )}
        </div>
        <label className="field">
          <span className="field__label">Branch padrão</span>
          <select
            className="field__input field__input--mono"
            value={input.default_branch}
            onChange={(e) => set("default_branch", e.target.value)}
          >
            {branchOptions.map((b) => (
              <option key={b} value={b}>
                {b}
              </option>
            ))}
          </select>
        </label>
      </div>

      <div className="field">
        <span className="field__label">
          Comandos ao abrir{" "}
          <span className="field__hint">· rodam no terminal, em ordem, ao trocar para o repo</span>
        </span>
        {commands.length > 0 && (
          <ol className="commands">
            {commands.map((command, i) => (
              <li key={`${i}-${command}`} className="commands__item">
                <code>{command}</code>
                <button
                  type="button"
                  className="btn btn--small"
                  aria-label="Subir"
                  disabled={i === 0}
                  onClick={() => moveCommand(i, -1)}
                >
                  ↑
                </button>
                <button
                  type="button"
                  className="btn btn--small"
                  aria-label="Descer"
                  disabled={i === commands.length - 1}
                  onClick={() => moveCommand(i, 1)}
                >
                  ↓
                </button>
                <button
                  type="button"
                  className="btn btn--small btn--danger"
                  aria-label={`Remover ${command}`}
                  onClick={() => setCommands((list) => list.filter((_, j) => j !== i))}
                >
                  ✕
                </button>
              </li>
            ))}
          </ol>
        )}
        <div className="new-group">
          <input
            className="field__input field__input--mono"
            placeholder="ex.: docker compose up -d"
            value={newCommand}
            onChange={(e) => setNewCommand(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                addCommand();
              }
            }}
          />
          <button type="button" className="btn" onClick={addCommand}>
            Adicionar
          </button>
        </div>
      </div>

      <label className="toggle">
        <span>
          <span className="toggle__title">Fixar no trocador</span>
          <span className="toggle__hint">Aparece em "Fixados" mesmo sem uso recente</span>
        </span>
        <input
          type="checkbox"
          role="switch"
          checked={input.pinned}
          onChange={(e) => set("pinned", e.target.checked)}
        />
      </label>

      {error && (
        <p className="mgr__error" role="alert">
          {error}
        </p>
      )}

      {confirmDelete && (
        <div className="confirm" role="alertdialog" aria-label="Confirmar remoção">
          <p>
            Remover <strong>{input.name}</strong> do dev-bar? Só o cadastro é apagado: a pasta{" "}
            <code>{input.path}</code> continua no disco.
          </p>
          <div className="confirm__actions">
            <button type="button" className="btn" onClick={() => setConfirmDelete(false)}>
              Manter
            </button>
            <button type="button" className="btn btn--danger" onClick={remove}>
              Remover cadastro
            </button>
          </div>
        </div>
      )}

      <footer className="repo-form__footer">
        <span className="repo-form__note">Salvo em dev-bar.db (SQLite local)</span>
        {target.kind === "edit" && !confirmDelete && (
          <button type="button" className="btn btn--danger" onClick={() => setConfirmDelete(true)}>
            Remover
          </button>
        )}
        <button type="button" className="btn" onClick={() => onDone(null)}>
          Cancelar
        </button>
        <button type="submit" className="btn btn--primary" disabled={saving}>
          {target.kind === "new" ? "Cadastrar" : "Salvar"}
        </button>
      </footer>
    </form>
  );
}
