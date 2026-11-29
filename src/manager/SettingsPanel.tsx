import { useEffect, useRef, useState, type ReactNode } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { AppWindow, Keyboard, LayoutGrid, Power, RefreshCw, type LucideIcon } from "lucide-react";
import { api, errorText, type AppsInfo, type UpdateStatus } from "../api";
import { useSettings, DEFAULT_SETTINGS } from "../hooks/useSettings";
import { displayShortcut, shortcutFromEvent } from "../shortcutText";

type ShortcutAction = "open_switcher" | "toggle_pill" | "show_pill";

const SECTIONS: { id: string; label: string; icon: LucideIcon }[] = [
  { id: "barra", label: "Barra", icon: AppWindow },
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
export function SettingsPanel({ update }: { update: UpdateStatus | null }) {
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
        <Section id="barra" title="Barra">
          <Row
            top
            title="Posição"
            hint="Borda onde a barra aparece ao encostar o mouse; o trocador abre no mesmo lugar. Você também pode arrastar a barra para qualquer borda; escolher uma borda aqui a coloca no centro dela."
          >
            <PositionPicker
              current={settings["island.position"]}
              offset={Number(settings["island.offset"] ?? "0.5")}
            />
          </Row>
          <OffsetRow current={settings["island.offset"]} />
          <HoverDelayRow current={settings["island.hover_delay"]} />
          <Row title="Barra ativa" hint="Desligada, a barra só abre pelos atalhos.">
            <SettingSwitch
              label="Barra ativa"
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
            title="Ligar ou desligar a barra"
            hint="Atalho global."
            current={settings["shortcut.toggle_pill"] ?? DEFAULT_SETTINGS["shortcut.toggle_pill"]}
          />
          <ShortcutRow
            action="show_pill"
            title="Mostrar a barra"
            hint="Atalho global. Mostra a barra por alguns segundos, como ao parar o mouse na borda."
            current={settings["shortcut.show_pill"] ?? DEFAULT_SETTINGS["shortcut.show_pill"]}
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
          <Row
            title="Procurar atualizações sozinho"
            hint="Ao abrir e uma vez por dia. Baixa em segundo plano e só instala quando você pedir."
          >
            <SettingSwitch
              label="Procurar atualizações sozinho"
              checked={settings["update.auto"] !== "false"}
              onChange={(on) => api.setSetting("update.auto", on ? "true" : "false")}
            />
          </Row>
          {update && <UpdateRow status={update} />}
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
  { value: "bottom", label: "Base" },
  { value: "left", label: "Esquerda" },
];

/** Marcador da miniatura no ponto da borda (`offset` de 0 a 1). */
function markerStyle(edge: string, offset: number) {
  const pct = `${Math.round(offset * 100)}%`;
  return edge === "top" || edge === "bottom"
    ? { left: `clamp(5px, calc(${pct} - 17px), calc(100% - 39px))` }
    : { top: `clamp(5px, calc(${pct} - 12px), calc(100% - 29px))` };
}

function PositionPicker({ current, offset }: { current: string; offset: number }) {
  const safeOffset = Number.isFinite(offset) ? offset : 0.5;
  return (
    <div className="positions" role="radiogroup" aria-label="Borda da barra">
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
            <span style={markerStyle(p.value, safeOffset)} />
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

/** Ponto da borda onde fica o centro da barra (0% = início, 100% = fim). */
function OffsetRow({ current }: { current: string }) {
  const [value, setValue] = useState(Math.round(Number(current ?? "0.5") * 100));
  const [error, setError] = useState<string | null>(null);

  useEffect(() => setValue(Math.round(Number(current ?? "0.5") * 100)), [current]);

  const save = (pct: number) =>
    api
      .setSetting("island.offset", (pct / 100).toFixed(3))
      .then(() => setError(null))
      .catch((e) => setError(errorText(e)));

  return (
    <Row
      title="Ponto da borda"
      hint="Da esquerda para a direita no topo e na base; de cima para baixo nas laterais."
      error={error}
    >
      <input
        type="range"
        className="range"
        min={0}
        max={100}
        aria-label="Ponto da borda"
        value={value}
        onChange={(e) => {
          setValue(Number(e.target.value));
          save(Number(e.target.value));
        }}
      />
      <span className="value mono range__value">{value}%</span>
      <button
        type="button"
        className="btn btn--small"
        disabled={value === 50}
        onClick={() => {
          setValue(50);
          save(50);
        }}
      >
        Centralizar
      </button>
    </Row>
  );
}

const HOVER_DELAYS = [
  { label: "Imediato", ms: "0" },
  { label: "0,3 s", ms: "300" },
  { label: "0,6 s", ms: "600" },
  { label: "1 s", ms: "1000" },
];

/** Quanto tempo o cursor fica parado na borda antes de a barra aparecer. */
function HoverDelayRow({ current }: { current: string }) {
  const [error, setError] = useState<string | null>(null);
  return (
    <Row
      title="Atraso para mostrar"
      hint="Passar pela borda rápido, a caminho de uma aba do navegador, não abre a barra."
      error={error}
    >
      <div className="presets" role="radiogroup" aria-label="Atraso para mostrar a barra">
        {HOVER_DELAYS.map((d) => (
          <button
            key={d.ms}
            type="button"
            role="radio"
            aria-checked={(current ?? "300") === d.ms}
            className="preset"
            onClick={() =>
              api
                .setSetting("island.hover_delay", d.ms)
                .then(() => setError(null))
                .catch((e) => setError(errorText(e)))
            }
          >
            {d.label}
          </button>
        ))}
      </div>
    </Row>
  );
}

/** Texto do estado da atualização. */
function updateText(s: UpdateStatus): string {
  switch (s.phase) {
    case "checking":
      return "Procurando atualizações…";
    case "downloading":
      return `Baixando a versão ${s.version}…`;
    case "up_to_date":
      return "Você está na versão mais recente.";
    case "ready":
      return `A versão ${s.version} está pronta para instalar.`;
    case "unsupported":
      return "Rodando do código: sem atualização automática.";
    case "error":
    case "idle":
      return "As atualizações vêm das releases no GitHub.";
  }
}

/** Versão instalada, procura manual e instalação. */
function UpdateRow({ status }: { status: UpdateStatus }) {
  const [error, setError] = useState<string | null>(null);
  const busy = status.phase === "checking" || status.phase === "downloading";
  const ready = status.phase === "ready";

  return (
    <Row
      title={`Versão ${status.current}`}
      hint={updateText(status)}
      error={error ?? (status.error && `Não foi possível atualizar: ${status.error}`)}
    >
      <button
        type="button"
        className={ready ? "btn btn--primary" : "btn"}
        disabled={busy || status.phase === "unsupported"}
        onClick={() => {
          setError(null);
          (ready ? api.installUpdate() : api.checkUpdates()).catch((e) => setError(errorText(e)));
        }}
      >
        {ready ? "Reiniciar e atualizar" : busy ? "Aguarde…" : "Procurar atualizações"}
      </button>
    </Row>
  );
}
