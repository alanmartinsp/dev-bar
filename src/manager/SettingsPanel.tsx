import { useEffect, useState } from "react";
import { api, errorText } from "../api";
import { useSettings, DEFAULT_SETTINGS } from "../hooks/useSettings";
import { displayShortcut, shortcutFromEvent } from "../shortcutText";

type ShortcutAction = "open_switcher" | "toggle_pill";

const SHORTCUTS: { action: ShortcutAction; key: string; label: string }[] = [
  { action: "open_switcher", key: "shortcut.open_switcher", label: "Abrir o trocador" },
  { action: "toggle_pill", key: "shortcut.toggle_pill", label: "Ligar ou desligar a pílula" },
];

/** Atalhos dentro do trocador: fixos, só para consulta. */
const FIXED_SHORTCUTS = [
  ["1–4", "Abrir um dos 4 recentes (com a busca vazia)"],
  ["↑ / ↓", "Navegar na lista"],
  ["Enter", "Abrir o selecionado"],
  ["Ctrl+U", "Pull no selecionado (só fast-forward, árvore limpa, branch padrão)"],
  ["Ctrl+T", "Abrir o terminal na pasta do selecionado"],
  ["Ctrl+O", "Abrir a página do repositório do selecionado"],
  ["Ctrl+P", "Fixar ou desafixar o selecionado"],
  ["Esc", "Voltar para a pílula"],
];

/** Aba Configurações (T28): atalhos, agenda do fetch, paralelismo e terminal. */
export function SettingsPanel() {
  const { settings } = useSettings();

  return (
    <div className="settings">
      <section className="settings__section">
        <h2>Ilha</h2>
        <PositionRow current={settings["island.position"]} />
      </section>

      <section className="settings__section">
        <h2>Atalhos globais</h2>
        {SHORTCUTS.map((s) => (
          <ShortcutRow
            key={s.action}
            action={s.action}
            label={s.label}
            current={settings[s.key] ?? DEFAULT_SETTINGS[s.key]}
          />
        ))}
        <h3>No trocador</h3>
        <dl className="settings__fixed">
          {FIXED_SHORTCUTS.map(([keys, what]) => (
            <div key={keys}>
              <dt>
                <kbd>{keys}</kbd>
              </dt>
              <dd>{what}</dd>
            </div>
          ))}
        </dl>
      </section>

      <section className="settings__section">
        <h2>Busca em segundo plano (fetch)</h2>
        <CronRow current={settings["fetch.cron"]} />
        <ParallelRow current={settings["fetch.max_parallel"]} />
      </section>

      <section className="settings__section">
        <h2>Inicialização</h2>
        <AutostartRow />
      </section>

      <section className="settings__section">
        <h2>Terminal</h2>
        <label className="field settings__narrow">
          <span className="field__label">Terminal padrão</span>
          <select className="field__input" value={settings["terminal.default"]} disabled>
            <option value="windows-terminal">Windows Terminal</option>
          </select>
          <span className="field__hint">No MVP, só o Windows Terminal é suportado.</span>
        </label>
      </section>
    </div>
  );
}

/** Captura a combinação pressionada e troca o atalho na hora. */
function ShortcutRow({
  action,
  label,
  current,
}: {
  action: ShortcutAction;
  label: string;
  current: string;
}) {
  const [capturing, setCapturing] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);

  const save = (accel: string) => {
    setCapturing(false);
    api
      .setShortcut(action, accel)
      .then(() => {
        setError(null);
        setSaved(true);
      })
      .catch((e) => setError(errorText(e)));
  };

  return (
    <div className="settings__row">
      <span className="settings__label">{label}</span>
      <input
        className="field__input field__input--mono settings__capture"
        readOnly
        aria-label={`Atalho para ${label}`}
        value={capturing ? "Pressione o novo atalho…" : displayShortcut(current)}
        onFocus={() => {
          setCapturing(true);
          setSaved(false);
        }}
        onBlur={() => setCapturing(false)}
        onKeyDown={(e) => {
          if (!capturing) return;
          e.preventDefault();
          if (e.key === "Escape") {
            setCapturing(false);
            (e.target as HTMLInputElement).blur();
            return;
          }
          const accel = shortcutFromEvent(e.nativeEvent);
          if (accel) {
            save(accel);
            (e.target as HTMLInputElement).blur();
          }
        }}
      />
      {saved && !error && <span className="settings__ok">✓ salvo</span>}
      {error && <p className="settings__error">{error}</p>}
    </div>
  );
}

/** Expressão cron com prévia das próximas execuções. */
function CronRow({ current }: { current: string }) {
  const [value, setValue] = useState(current);
  const [preview, setPreview] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);

  useEffect(() => setValue(current), [current]);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      api
        .previewCron(value)
        .then((runs) => {
          setPreview(runs);
          setError(null);
        })
        .catch((e) => {
          setPreview([]);
          setError(errorText(e));
        });
    }, 250);
    return () => window.clearTimeout(timer);
  }, [value]);

  const save = (expr: string) =>
    api
      .setSetting("fetch.cron", expr)
      .then(() => setSaved(true))
      .catch((e) => setError(errorText(e)));

  return (
    <div className="settings__row settings__row--stack">
      <label className="field">
        <span className="field__label">Agenda (expressão cron)</span>
        <input
          className="field__input field__input--mono"
          value={value}
          onChange={(e) => {
            setValue(e.target.value);
            setSaved(false);
          }}
          aria-invalid={!!error}
        />
        <span className="field__hint">
          {error ?? (preview.length ? `Próximas: ${preview.join(", ")}` : "…")}
        </span>
      </label>
      <div className="settings__buttons">
        <button
          className="btn"
          onClick={() => {
            setValue(DEFAULT_SETTINGS["fetch.cron"]);
            save(DEFAULT_SETTINGS["fetch.cron"]);
          }}
        >
          Restaurar padrão (a cada 2 h)
        </button>
        <button
          className="btn btn--primary"
          disabled={!!error || value === current}
          onClick={() => save(value)}
        >
          Salvar agenda
        </button>
        {saved && <span className="settings__ok">✓ salvo</span>}
      </div>
    </div>
  );
}

function ParallelRow({ current }: { current: string }) {
  const [error, setError] = useState<string | null>(null);
  return (
    <label className="field settings__narrow">
      <span className="field__label">Repos buscados ao mesmo tempo</span>
      <input
        className="field__input"
        type="number"
        min={1}
        max={8}
        value={current}
        onChange={(e) =>
          api
            .setSetting("fetch.max_parallel", e.target.value)
            .then(() => setError(null))
            .catch((err) => setError(errorText(err)))
        }
      />
      <span className="field__hint">
        {error ?? "De 1 a 8. Menos paralelismo pesa menos na máquina."}
      </span>
    </label>
  );
}

/** Iniciar junto com o Windows (T31). */
function AutostartRow() {
  const [enabled, setEnabled] = useState<boolean | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api
      .getAutostart()
      .then(setEnabled)
      .catch((e) => setError(errorText(e)));
  }, []);

  return (
    <label className="toggle settings__narrow-toggle">
      <span>
        <span className="toggle__title">Iniciar com o Windows</span>
        <span className="toggle__hint">
          {error ?? "O dev-bar abre sozinho ao entrar no Windows e fica na bandeja."}
        </span>
      </span>
      <input
        type="checkbox"
        role="switch"
        checked={!!enabled}
        disabled={enabled === null}
        onChange={(e) => {
          const next = e.target.checked;
          api
            .setAutostart(next)
            .then(() => setEnabled(next))
            .catch((err) => setError(errorText(err)));
        }}
      />
    </label>
  );
}

const POSITIONS = [
  { value: "top", label: "Topo", hint: "Centralizada no topo da tela, na horizontal." },
  {
    value: "right",
    label: "Direita",
    hint: "No meio da borda direita, na vertical. O trocador abre encostado na mesma borda.",
  },
];

/** Posição da ilha: topo ou borda direita, aplicada na hora. */
function PositionRow({ current }: { current: string }) {
  const [error, setError] = useState<string | null>(null);
  const selected = POSITIONS.find((p) => p.value === current) ?? POSITIONS[0];
  return (
    <div className="settings__row settings__row--stack">
      <span className="field__label" id="island-position">
        Posição da ilha
      </span>
      <div className="segmented" role="radiogroup" aria-labelledby="island-position">
        {POSITIONS.map((p) => (
          <button
            key={p.value}
            type="button"
            role="radio"
            aria-checked={selected.value === p.value}
            className="segmented__item"
            onClick={() =>
              api
                .setSetting("island.position", p.value)
                .then(() => setError(null))
                .catch((e) => setError(errorText(e)))
            }
          >
            <span
              className={`segmented__preview segmented__preview--${p.value}`}
              aria-hidden="true"
            >
              <span />
            </span>
            {p.label}
          </button>
        ))}
      </div>
      <span className="field__hint">{error ?? selected.hint}</span>
    </div>
  );
}
