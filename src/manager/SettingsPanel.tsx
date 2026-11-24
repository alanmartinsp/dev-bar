import { useEffect, useRef, useState, type ReactNode } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { AppWindow, Keyboard, LayoutGrid, Power, RefreshCw, type LucideIcon } from "lucide-react";
import { api, errorText, type AppsInfo } from "../api";
import { useSettings, DEFAULT_SETTINGS } from "../hooks/useSettings";
import { displayShortcut, shortcutFromEvent } from "../shortcutText";

type ShortcutAction = "open_switcher" | "toggle_pill";

const SECTIONS: { id: string; label: string; icon: LucideIcon }[] = [
  { id: "ilha", label: "Ilha", icon: AppWindow },
  { id: "aplicativos", label: "Aplicativos", icon: LayoutGrid },
  { id: "atalhos", label: "Atalhos", icon: Keyboard },
  { id: "fetch", label: "Busca automática", icon: RefreshCw },
  { id: "sistema", label: "Sistema", icon: Power },
];

/** Atalhos dentro do trocador: fixos, só para consulta. */
const FIXED_SHORTCUTS = [
  ["1–4", "Abrir um recente (busca vazia)"],
  ["Ctrl+U", "Pull seguro"],
  ["↑ ↓", "Navegar"],
  ["Ctrl+T", "Terminal"],
  ["Enter", "Abrir no editor"],
  ["Ctrl+E", "Explorador de Arquivos"],
  ["Ctrl+O", "Página do repo"],
  ["Esc", "Fechar"],
  ["Ctrl+P", "Fixar"],
];

/** Aba Configurações: cada opção é uma linha com explicação e controle. */
export function SettingsPanel() {
  const { settings } = useSettings();
  const scrollRef = useRef<HTMLElement>(null);
  const [active, setActive] = useState(SECTIONS[0].id);
  const [version, setVersion] = useState<string | null>(null);

  useEffect(() => {
    getVersion()
      .then(setVersion)
      .catch(() => setVersion(null));
  }, []);

  // Destaca no menu a seção que está no topo da área rolável.
  useEffect(() => {
    const root = scrollRef.current;
    if (!root) return;
    const onScroll = () => {
      const top = root.getBoundingClientRect().top + 40;
      let current = SECTIONS[0].id;
      for (const s of SECTIONS) {
        const el = document.getElementById(s.id);
        if (el && el.getBoundingClientRect().top <= top) current = s.id;
      }
      if (root.scrollTop + root.clientHeight >= root.scrollHeight - 4) {
        current = SECTIONS[SECTIONS.length - 1].id;
      }
      setActive(current);
    };
    root.addEventListener("scroll", onScroll);
    return () => root.removeEventListener("scroll", onScroll);
  }, []);

  return (
    <div className="settings">
      <nav className="settings__nav" aria-label="Seções">
        {SECTIONS.map(({ id, label, icon: Icon }) => (
          <a
            key={id}
            href={`#${id}`}
            className="navlink"
            aria-current={active === id ? "true" : undefined}
            onClick={(e) => {
              e.preventDefault();
              document.getElementById(id)?.scrollIntoView({ behavior: "smooth" });
              setActive(id);
            }}
          >
            <Icon size={16} aria-hidden="true" />
            {label}
          </a>
        ))}
        <span className="spacer" />
        {version && <span className="hint settings__version">dev-bar {version}</span>}
      </nav>

      <main className="settings__main" ref={scrollRef}>
        <Section id="ilha" title="Ilha">
          <Row
            title="Posição"
            hint="Onde a pílula aparece ao encostar o mouse. O trocador abre na mesma borda."
          >
            <PositionPicker current={settings["island.position"]} />
          </Row>
          <Row title="Pílula ativa" hint="Desligada, a ilha só abre pelo atalho do trocador.">
            <SettingSwitch
              label="Pílula ativa"
              checked={settings["pill.hidden"] !== "true"}
              onChange={(on) => api.setSetting("pill.hidden", on ? "false" : "true")}
            />
          </Row>
        </Section>

        <Section id="aplicativos" title="Aplicativos">
          <AppsRows settings={settings} />
        </Section>

        <Section id="atalhos" title="Atalhos">
          <ShortcutRow
            action="open_switcher"
            title="Abrir o trocador"
            hint="Atalho global, funciona em qualquer app."
            current={
              settings["shortcut.open_switcher"] ?? DEFAULT_SETTINGS["shortcut.open_switcher"]
            }
          />
          <ShortcutRow
            action="toggle_pill"
            title="Ligar ou desligar a pílula"
            hint="Atalho global."
            current={settings["shortcut.toggle_pill"] ?? DEFAULT_SETTINGS["shortcut.toggle_pill"]}
          />
          <div className="fixed-keys">
            <span className="eyebrow">Dentro do trocador</span>
            <dl>
              {FIXED_SHORTCUTS.map(([keys, what]) => (
                <div key={keys}>
                  <dt>
                    <kbd>{keys}</kbd>
                  </dt>
                  <dd>{what}</dd>
                </div>
              ))}
            </dl>
          </div>
        </Section>

        <Section id="fetch" title="Busca automática (fetch)">
          <CronRow current={settings["fetch.cron"]} />
          <ParallelRow current={settings["fetch.max_parallel"]} />
        </Section>

        <Section id="sistema" title="Sistema">
          <AutostartRow />
        </Section>
      </main>
    </div>
  );
}

function Section({ id, title, children }: { id: string; title: string; children: ReactNode }) {
  return (
    <section id={id} className="sset">
      <h2>{title}</h2>
      <div className="card card--rows">{children}</div>
    </section>
  );
}

function Row({
  title,
  hint,
  error,
  top = false,
  children,
}: {
  title: string;
  hint: string;
  error?: string | null;
  top?: boolean;
  children: ReactNode;
}) {
  return (
    <div className={`srow ${top ? "srow--top" : ""}`}>
      <div className="srow__text">
        <span className="srow__title">{title}</span>
        <span className={error ? "srow__error" : "hint"}>{error ?? hint}</span>
      </div>
      <div className="srow__control">{children}</div>
    </div>
  );
}

function SettingSwitch({
  label,
  checked,
  disabled,
  onChange,
}: {
  label: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (on: boolean) => Promise<unknown>;
}) {
  return (
    <input
      type="checkbox"
      role="switch"
      className="switch"
      aria-label={label}
      checked={checked}
      disabled={disabled}
      onChange={(e) => onChange(e.target.checked).catch((err) => console.error(errorText(err)))}
    />
  );
}

const POSITIONS = [
  { value: "top", label: "Topo" },
  { value: "right", label: "Direita" },
];

function PositionPicker({ current }: { current: string }) {
  return (
    <div className="positions" role="radiogroup" aria-label="Posição da ilha">
      {POSITIONS.map((p) => (
        <button
          key={p.value}
          type="button"
          role="radio"
          aria-checked={(current ?? "top") === p.value}
          className="position"
          onClick={() => api.setSetting("island.position", p.value).catch(console.error)}
        >
          <span className={`position__screen position__screen--${p.value}`} aria-hidden="true">
            <span />
          </span>
          {p.label}
        </button>
      ))}
    </div>
  );
}

/** Mostra o atalho como teclas; "Alterar" captura a próxima combinação. */
function ShortcutRow({
  action,
  title,
  hint,
  current,
}: {
  action: ShortcutAction;
  title: string;
  hint: string;
  current: string;
}) {
  const [capturing, setCapturing] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const save = (accel: string) => {
    setCapturing(false);
    api
      .setShortcut(action, accel)
      .then(() => setError(null))
      .catch((e) => setError(errorText(e)));
  };

  return (
    <Row
      title={title}
      hint={capturing ? "Pressione a nova combinação (Esc cancela)." : hint}
      error={error}
    >
      <span className={`keys ${capturing ? "keys--capturing" : ""}`}>
        {capturing ? (
          <kbd>…</kbd>
        ) : (
          displayShortcut(current)
            .split("+")
            .map((k) => <kbd key={k}>{k}</kbd>)
        )}
      </span>
      <button
        type="button"
        className="btn"
        aria-label={`Alterar o atalho para ${title}`}
        onClick={() => {
          setCapturing(true);
          setError(null);
        }}
        onBlur={() => setCapturing(false)}
        onKeyDown={(e) => {
          if (!capturing) return;
          e.preventDefault();
          if (e.key === "Escape") {
            setCapturing(false);
            return;
          }
          const accel = shortcutFromEvent(e.nativeEvent);
          if (accel) save(accel);
        }}
      >
        {capturing ? "Gravando…" : "Alterar"}
      </button>
    </Row>
  );
}

const CRON_PRESETS = [
  { label: "1 h", expr: "0 * * * *" },
  { label: "2 h", expr: "0 */2 * * *" },
  { label: "4 h", expr: "0 */4 * * *" },
  { label: "Dias úteis 9h", expr: "0 9 * * 1-5" },
];

/** Frequência do fetch: opções prontas ou uma expressão cron. */
function CronRow({ current }: { current: string }) {
  const preset = CRON_PRESETS.find((p) => p.expr === current);
  const [custom, setCustom] = useState(!preset);
  const [value, setValue] = useState(current);
  const [preview, setPreview] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => setValue(current), [current]);
  useEffect(() => {
    if (!CRON_PRESETS.some((p) => p.expr === current)) setCustom(true);
  }, [current]);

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
    api.setSetting("fetch.cron", expr).catch((e) => setError(errorText(e)));

  return (
    <Row
      top
      title="Frequência"
      hint="Busca novidades do remoto em segundo plano. Nunca altera seus arquivos."
    >
      <div className="cron">
        <div className="presets" role="radiogroup" aria-label="Frequência do fetch">
          {CRON_PRESETS.map((p) => (
            <button
              key={p.expr}
              type="button"
              role="radio"
              aria-checked={!custom && current === p.expr}
              className="preset"
              onClick={() => {
                setCustom(false);
                setValue(p.expr);
                save(p.expr);
              }}
            >
              {p.label}
            </button>
          ))}
          <button
            type="button"
            role="radio"
            aria-checked={custom}
            className="preset"
            onClick={() => setCustom(true)}
          >
            Personalizado
          </button>
        </div>
        {custom && (
          <div className="cron__custom">
            <span className="hint">cron</span>
            <input
              className="input input--small mono"
              aria-label="Expressão cron"
              aria-invalid={!!error}
              value={value}
              onChange={(e) => setValue(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && !error && value !== current && save(value)}
            />
            <button
              type="button"
              className="btn btn--small btn--primary"
              disabled={!!error || value === current}
              onClick={() => save(value)}
            >
              Salvar
            </button>
          </div>
        )}
        <span className={error ? "srow__error" : "hint"}>
          {error ??
            (preview.length ? (
              <>
                Próximas: <span className="value">{preview.join(" · ")}</span>
              </>
            ) : (
              "…"
            ))}
        </span>
      </div>
    </Row>
  );
}

function ParallelRow({ current }: { current: string }) {
  const [error, setError] = useState<string | null>(null);
  return (
    <Row title="Repos ao mesmo tempo" hint="Menos paralelismo pesa menos na máquina." error={error}>
      <input
        type="range"
        className="range"
        min={1}
        max={8}
        aria-label="Repos buscados ao mesmo tempo"
        value={current}
        onChange={(e) =>
          api
            .setSetting("fetch.max_parallel", e.target.value)
            .then(() => setError(null))
            .catch((err) => setError(errorText(err)))
        }
      />
      <span className="value mono range__value">{current}</span>
    </Row>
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
    <Row
      title="Iniciar com o Windows"
      hint="Abre sozinho ao entrar e fica na bandeja."
      error={error}
    >
      <SettingSwitch
        label="Iniciar com o Windows"
        checked={!!enabled}
        disabled={enabled === null}
        onChange={(on) =>
          api
            .setAutostart(on)
            .then(() => setEnabled(on))
            .catch((err) => setError(errorText(err)))
        }
      />
    </Row>
  );
}

/** Valor do select que pede um programa por caminho. */
const CUSTOM = "custom";

/**
 * Editor que abre os projetos (Enter no trocador) e shell do terminal
 * (Ctrl+T e comandos ao abrir). Lista os conhecidos com o que foi detectado.
 */
function AppsRows({ settings }: { settings: Record<string, string> }) {
  const [apps, setApps] = useState<AppsInfo | null>(null);
  const [editorError, setEditorError] = useState<string | null>(null);
  const [terminalError, setTerminalError] = useState<string | null>(null);

  useEffect(() => {
    api
      .listApps()
      .then(setApps)
      .catch((e) => setEditorError(errorText(e)));
  }, []);

  const editorId = settings["editor.default"] ?? "vscode";
  const customPath = settings["editor.custom_path"] ?? "";
  const terminalId = settings["terminal.default"] ?? "windows-terminal";
  const editor = apps?.editors.find((e) => e.id === editorId);
  const terminal = apps?.terminals.find((t) => t.id === terminalId);

  /** Escolhe o programa e só então passa a usar o editor personalizado. */
  const pickCustom = () =>
    api
      .pickProgram()
      .then(async (picked) => {
        if (!picked) return;
        await api.setSetting("editor.custom_path", picked);
        await api.setSetting("editor.default", CUSTOM);
        setEditorError(null);
      })
      .catch((e) => setEditorError(errorText(e)));

  const chooseEditor = (id: string) => {
    if (id === CUSTOM && !customPath) {
      pickCustom();
      return;
    }
    api
      .setSetting("editor.default", id)
      .then(() => setEditorError(null))
      .catch((e) => setEditorError(errorText(e)));
  };

  const editorHint =
    editorId === CUSTOM
      ? customPath
      : editor?.path
        ? editor.path
        : apps
          ? "Não encontrado nas pastas padrão; será chamado pelo PATH."
          : "Abre o projeto no Enter do trocador.";

  const terminalHint = !apps
    ? "Usado no Ctrl+T e nos comandos ao abrir."
    : !apps.windows_terminal
      ? null
      : terminalId === "windows-terminal"
        ? "Abre o perfil padrão do Windows Terminal. Comandos ao abrir rodam no PowerShell."
        : terminal?.path
          ? `Abre no Windows Terminal: ${terminal.path}`
          : "Não encontrado neste computador.";

  return (
    <>
      <Row title="Editor" hint={editorHint} error={editorError}>
        <select
          className="input input--small"
          aria-label="Editor"
          value={editorId}
          onChange={(e) => chooseEditor(e.target.value)}
        >
          {(apps?.editors ?? []).map((e) => (
            <option key={e.id} value={e.id} disabled={!e.path && e.id !== editorId}>
              {e.path ? e.label : `${e.label} (não encontrado)`}
            </option>
          ))}
          {!apps && <option value={editorId}>{editorId}</option>}
          <option value={CUSTOM}>Outro programa…</option>
        </select>
        {editorId === CUSTOM && (
          <button type="button" className="btn btn--small" onClick={pickCustom}>
            Escolher…
          </button>
        )}
      </Row>
      <Row
        title="Terminal"
        hint={terminalHint ?? ""}
        error={
          terminalError ??
          (apps && !apps.windows_terminal ? "O Windows Terminal (wt) não foi encontrado." : null)
        }
      >
        <select
          className="input input--small"
          aria-label="Terminal"
          value={terminalId}
          onChange={(e) =>
            api
              .setSetting("terminal.default", e.target.value)
              .then(() => setTerminalError(null))
              .catch((err) => setTerminalError(errorText(err)))
          }
        >
          {(apps?.terminals ?? []).map((t) => (
            <option key={t.id} value={t.id} disabled={!t.path && t.id !== terminalId}>
              {t.path ? t.label : `${t.label} (não encontrado)`}
            </option>
          ))}
          {!apps && <option value={terminalId}>{terminalId}</option>}
        </select>
      </Row>
    </>
  );
}
