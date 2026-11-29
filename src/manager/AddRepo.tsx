import { useState } from "react";
import { AlertTriangle, Check, ChevronRight, Folder } from "lucide-react";
import type { FolderInfo, Group, Repo } from "../api";
import { BranchField, CommandsEditor, GroupField, PageUrlField } from "./repoFields";
import { useRepoDraft } from "./useRepoDraft";

type AddRepoProps = {
  info: FolderInfo;
  groups: Group[];
  picking: boolean;
  dragging: boolean;
  onPickAgain: () => void;
  onCancel: () => void;
  onAdded: (repo: Repo) => void;
};

/** Página de cadastro de uma pasta já validada como repositório git. */
export function AddRepo({
  info,
  groups,
  picking,
  dragging,
  onPickAgain,
  onCancel,
  onAdded,
}: AddRepoProps) {
  const draft = useRepoDraft({ kind: "new", info }, onAdded);
  const { input, set } = draft;
  const [showCommands, setShowCommands] = useState(false);

  return (
    <div className="add">
      <form
        className="add__inner"
        onSubmit={(e) => {
          e.preventDefault();
          draft.save();
        }}
      >
        <nav className="crumbs" aria-label="Caminho">
          <button type="button" className="crumbs__link" onClick={onCancel}>
            Repositórios
          </button>
          <ChevronRight size={13} aria-hidden="true" />
          <span>Adicionar</span>
        </nav>
        <h1 className="add__title">Adicionar repositório</h1>

        <div className={`drop ${dragging ? "drop--over" : ""}`}>
          <span className="drop__icon">
            <Folder size={22} aria-hidden="true" />
          </span>
          <span className="drop__text">
            <span className="mono">{info.path}</span>
            <span className="hint">Arraste outra pasta para cá ou escolha de novo.</span>
          </span>
          <button type="button" className="btn" onClick={onPickAgain} disabled={picking}>
            Escolher pasta…
          </button>
        </div>

        <section className="card card--tight">
          <span className="eyebrow">Detectado na pasta</span>
          <Detected ok>É um repositório Git</Detected>
          {info.remote_url ? (
            <Detected ok>
              Remoto <code>origin</code>: <code>{info.remote_url}</code>
            </Detected>
          ) : (
            <Detected>Sem remoto origin: o fetch fica indisponível</Detected>
          )}
          {info.default_branch ? (
            <Detected ok>
              Branch padrão sugerida: <code>{info.default_branch}</code>
            </Detected>
          ) : (
            <Detected>Branch padrão não detectada: escolha abaixo</Detected>
          )}
        </section>

        <div className="cards-2 cards-2--plain">
          <label className="field">
            <span className="field__label">Nome</span>
            <input
              className="input"
              value={input.name}
              required
              autoFocus
              onChange={(e) => set("name", e.target.value)}
            />
          </label>
          <GroupField
            value={input.group_id}
            groups={groups}
            onChange={(id) => set("group_id", id)}
            onError={draft.setError}
          />
        </div>

        <BranchField
          value={input.default_branch}
          onChange={(b) => set("default_branch", b)}
          hint="O estado “atrás” e o pull comparam sempre com ela."
        />

        <PageUrlField
          value={input.page_url}
          defaultUrl={info.default_page_url}
          onChange={(url) => set("page_url", url)}
        />

        <div className="add__more">
          <button
            type="button"
            className="disclosure"
            aria-expanded={showCommands}
            onClick={() => setShowCommands((v) => !v)}
          >
            <ChevronRight size={14} aria-hidden="true" />
            Comandos ao abrir <span className="hint">(opcional)</span>
          </button>
          {showCommands && (
            <CommandsEditor commands={draft.commands} onChange={draft.setCommands} />
          )}
        </div>

        {draft.error && (
          <p className="banner banner--error" role="alert">
            {draft.error}
          </p>
        )}

        <footer className="add__foot">
          <button type="button" className="btn" onClick={onCancel}>
            Cancelar
          </button>
          <button
            type="submit"
            className="btn btn--primary"
            disabled={draft.saving || !input.name.trim()}
          >
            Adicionar repositório
          </button>
        </footer>
      </form>
    </div>
  );
}

function Detected({ ok = false, children }: { ok?: boolean; children: React.ReactNode }) {
  return (
    <div className={`detected ${ok ? "" : "detected--warn"}`}>
      <span className="detected__icon">
        {ok ? (
          <Check size={12} strokeWidth={3} aria-label="ok" />
        ) : (
          <AlertTriangle size={12} strokeWidth={2.6} aria-label="atenção" />
        )}
      </span>
      <span>{children}</span>
    </div>
  );
}
