import { useState } from "react";
import { ArrowDown, ArrowUp, Plus, X } from "lucide-react";
import { api, errorText, type Group, type StoredStatus } from "../api";
import { avatarColors, initials } from "../avatar";
import { statusText } from "../statusText";

/** Avatar com as iniciais e a cor fixa do projeto. */
export function RepoAvatar({ name, size = 34 }: { name: string; size?: number }) {
  const { bg, fg } = avatarColors(name);
  return (
    <span
      className="avatar"
      aria-hidden="true"
      style={{
        width: size,
        height: size,
        background: bg,
        color: fg,
        fontSize: Math.round(size * 0.34),
        borderRadius: Math.round(size * 0.27),
      }}
    >
      {initials(name)}
    </span>
  );
}

/** Estado do repo em texto curto, com a cor do tom. */
export function StatusChip({
  status,
  defaultBranch,
}: {
  status: StoredStatus | null;
  defaultBranch: string;
}) {
  const text = statusText(status, defaultBranch);
  return (
    <span className={`status status--${text.tone}`} title={text.long}>
      {text.short}
    </span>
  );
}

/** Valor da opção "Novo grupo…" no seletor de grupo. */
const NEW_GROUP = "__new__";

export function GroupField({
  value,
  groups,
  onChange,
  onError,
}: {
  value: number | null;
  groups: Group[];
  onChange: (id: number | null) => void;
  onError: (message: string) => void;
}) {
  /** Nome do grupo sendo criado; `null` quando o campo mostra a lista. */
  const [draft, setDraft] = useState<string | null>(null);

  const create = async () => {
    if (!draft?.trim()) return;
    try {
      const group = await api.createGroup(draft);
      onChange(group.id);
      setDraft(null);
    } catch (err) {
      onError(errorText(err));
    }
  };

  return (
    <div className="field">
      <label className="field__label" htmlFor="repo-group">
        Grupo
      </label>
      {draft === null ? (
        <select
          id="repo-group"
          className="input"
          value={value ?? ""}
          onChange={(e) => {
            if (e.target.value === NEW_GROUP) setDraft("");
            else onChange(e.target.value ? Number(e.target.value) : null);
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
        <div className="inline-form">
          <input
            id="repo-group"
            className="input"
            placeholder="Nome do grupo"
            value={draft}
            autoFocus
            onChange={(e) => setDraft(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                create();
              } else if (e.key === "Escape") {
                setDraft(null);
              }
            }}
          />
          <button type="button" className="btn btn--primary" onClick={create}>
            Criar
          </button>
        </div>
      )}
    </div>
  );
}

const COMMON_BRANCHES = ["main", "master"];

/** Branch padrão: main / master em um toque, ou outra digitada. */
export function BranchField({
  value,
  onChange,
  hint,
}: {
  value: string;
  onChange: (branch: string) => void;
  hint?: string;
}) {
  const [other, setOther] = useState(!COMMON_BRANCHES.includes(value));

  return (
    <div className="field">
      <span className="field__label" id="default-branch">
        Branch padrão
      </span>
      <div className="branch-row">
        <div className="seg" role="radiogroup" aria-labelledby="default-branch">
          {COMMON_BRANCHES.map((b) => (
            <button
              key={b}
              type="button"
              role="radio"
              aria-checked={!other && value === b}
              className="seg__item mono"
              onClick={() => {
                setOther(false);
                onChange(b);
              }}
            >
              {b}
            </button>
          ))}
          <button
            type="button"
            role="radio"
            aria-checked={other}
            className="seg__item"
            onClick={() => setOther(true)}
          >
            outra…
          </button>
        </div>
        {other && (
          <input
            className="input mono branch-row__input"
            aria-label="Nome da branch padrão"
            placeholder="develop"
            value={COMMON_BRANCHES.includes(value) ? "" : value}
            autoFocus
            onChange={(e) => onChange(e.target.value.trim())}
          />
        )}
      </div>
      {hint && <span className="hint">{hint}</span>}
    </div>
  );
}

/** Lista ordenada dos comandos rodados no terminal ao trocar para o repo. */
export function CommandsEditor({
  commands,
  onChange,
}: {
  commands: string[];
  onChange: (commands: string[]) => void;
}) {
  const [draft, setDraft] = useState("");

  const add = () => {
    if (!draft.trim()) return;
    onChange([...commands, draft.trim()]);
    setDraft("");
  };
  const move = (i: number, delta: number) => {
    const j = i + delta;
    if (j < 0 || j >= commands.length) return;
    const next = [...commands];
    [next[i], next[j]] = [next[j], next[i]];
    onChange(next);
  };

  return (
    <div className="commands">
      {commands.length > 0 && (
        <ol className="commands__list">
          {commands.map((command, i) => (
            <li key={`${i}-${command}`} className="commands__item">
              <span className="commands__n">{i + 1}</span>
              <code>{command}</code>
              <button
                type="button"
                className="icon-btn"
                aria-label="Subir"
                disabled={i === 0}
                onClick={() => move(i, -1)}
              >
                <ArrowUp size={14} />
              </button>
              <button
                type="button"
                className="icon-btn"
                aria-label="Descer"
                disabled={i === commands.length - 1}
                onClick={() => move(i, 1)}
              >
                <ArrowDown size={14} />
              </button>
              <button
                type="button"
                className="icon-btn icon-btn--danger"
                aria-label={`Remover ${command}`}
                onClick={() => onChange(commands.filter((_, j) => j !== i))}
              >
                <X size={14} />
              </button>
            </li>
          ))}
        </ol>
      )}
      <div className="inline-form">
        <input
          className="input mono"
          aria-label="Novo comando"
          placeholder="ex.: npm run dev"
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              add();
            }
          }}
        />
        <button type="button" className="btn" onClick={add} disabled={!draft.trim()}>
          <Plus size={15} aria-hidden="true" />
          Adicionar
        </button>
      </div>
    </div>
  );
}
