import { useRef, type PointerEvent, type MouseEvent } from "react";
import {
  AlertTriangle,
  ArrowDown,
  Check,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  ChevronUp,
  Pencil,
  RefreshCw,
  Settings,
  type LucideIcon,
} from "lucide-react";
import type { SyncProgress } from "../api";
import { startIslandDrag } from "../core";
import { isVertical, type Anchor } from "../anchor";
import { CATEGORY_LABEL, type Health, type HealthCategory } from "../health";
import { timeAgo } from "../statusText";
import "./health.css";

/** Seta do botão de abrir: aponta para dentro da tela. */
const OPEN_ICON: Record<Anchor, LucideIcon> = {
  top: ChevronDown,
  bottom: ChevronUp,
  right: ChevronLeft,
  left: ChevronRight,
};

/** Distância, em px, que separa um arraste de um clique. */
const DRAG_THRESHOLD = 4;

/**
 * Arrastar a barra: passado o limite com o botão pressionado, o núcleo
 * entrega a janela ao Windows. O clique que encerra o arraste é ignorado.
 */
function useDrag() {
  const start = useRef<{ x: number; y: number; dragging: boolean } | null>(null);
  return {
    onPointerDown: (e: PointerEvent) => {
      start.current = e.button === 0 ? { x: e.screenX, y: e.screenY, dragging: false } : null;
    },
    onPointerMove: (e: PointerEvent) => {
      const s = start.current;
      if (!s || s.dragging || (e.buttons & 1) === 0) return;
      if (Math.hypot(e.screenX - s.x, e.screenY - s.y) > DRAG_THRESHOLD) {
        s.dragging = true;
        startIslandDrag().catch((err) => console.error("start_island_drag falhou", err));
      }
    },
    onClickCapture: (e: MouseEvent) => {
      if (start.current?.dragging) {
        e.stopPropagation();
        e.preventDefault();
      }
      start.current = null;
    },
  };
}

type HealthPillProps = {
  health: Health;
  anchor: Anchor;
  sync: SyncProgress | null;
  shortcutError: string | null;
  switcherKey: string;
  /** Versão baixada e pronta para instalar, se houver. */
  updateVersion: string | null;
  /** Abre o trocador, filtrado no grupo clicado (ou sem filtro). */
  onOpen: (filter: HealthCategory | null) => void;
  onSync: () => void;
  onAddRepo: () => void;
  /** Abre a janela do dev-bar (repositórios e configurações). */
  onSettings: () => void;
};

const ITEMS: { category: HealthCategory; icon: LucideIcon; tone: string }[] = [
  { category: "ok", icon: Check, tone: "ok" },
  { category: "atras", icon: ArrowDown, tone: "warn" },
  { category: "alterado", icon: Pencil, tone: "info" },
  { category: "problema", icon: AlertTriangle, tone: "danger" },
];

/**
 * Barra de saúde (protótipo B): resume todos os repos. Cada número abre o
 * trocador filtrado; o botão de sincronizar roda o "Sincronizar todos".
 * Horizontal no topo e na base da tela, vertical nas laterais. Arrastar a
 * barra a leva para outro ponto de qualquer borda.
 */
export function HealthPill({
  health,
  anchor,
  sync,
  shortcutError,
  switcherKey,
  updateVersion,
  onOpen,
  onSync,
  onAddRepo,
  onSettings,
}: HealthPillProps) {
  const vertical = isVertical(anchor);
  const alert = health.problema > 0 || !!shortcutError;
  const drag = useDrag();

  if (health.total === 0) {
    return (
      <div className={`hp ${vertical ? "hp--v" : ""}`} {...drag}>
        <button type="button" className="hp__empty" onClick={onAddRepo}>
          {vertical ? "+ Repo" : `Nenhum repositório · adicionar`}
        </button>
      </div>
    );
  }

  if (sync) {
    const pct = sync.total ? Math.round((sync.done / sync.total) * 100) : 0;
    return (
      <div
        className={`hp hp--sync ${vertical ? "hp--v" : ""}`}
        role="status"
        aria-label={`Sincronizando ${sync.done} de ${sync.total}`}
        {...drag}
      >
        <RefreshCw size={15} className="spin" aria-hidden="true" />
        {!vertical && <span className="hp__sync-label">Sincronizando</span>}
        <span className="hp__sync-count">
          {sync.done}/{sync.total}
        </span>
        <span className="hp__bar" style={{ [vertical ? "height" : "width"]: `${pct}%` }} />
      </div>
    );
  }

  const OpenIcon = OPEN_ICON[anchor];
  const openButton = (
    <button
      type="button"
      className="hp__btn hp__open"
      aria-label={`Abrir a lista de projetos (${switcherKey})`}
      title={`Abrir projetos (${switcherKey})`}
      onClick={(e) => {
        e.stopPropagation();
        onOpen(null);
      }}
    >
      <OpenIcon size={16} strokeWidth={2.4} aria-hidden="true" />
    </button>
  );

  return (
    <div
      className={`hp ${vertical ? "hp--v" : ""} ${alert ? "hp--alert" : ""}`}
      role="group"
      aria-label="Saúde dos repositórios"
      title={shortcutError ?? `Abrir projetos (${switcherKey}) · arraste para mover`}
      onClick={() => onOpen(null)}
      {...drag}
    >
      {vertical && openButton}
      {ITEMS.filter((i) => i.category === "ok" || health[i.category] > 0).map(
        ({ category, icon: Icon, tone }) => (
          <button
            key={category}
            type="button"
            className={`hp__count hp__count--${tone} ${category !== "ok" ? "hp__count--hot" : ""}`}
            aria-label={`${health[category]} ${CATEGORY_LABEL[category].toLowerCase()}: abrir filtrado`}
            title={`${CATEGORY_LABEL[category]}: ${health[category]}`}
            onClick={(e) => {
              e.stopPropagation();
              onOpen(category);
            }}
          >
            <Icon size={14} strokeWidth={2.4} aria-hidden="true" />
            {health[category]}
          </button>
        ),
      )}

      <span className="hp__divider" aria-hidden="true" />

      {shortcutError ? (
        <span className="hp__fetch hp__fetch--error" title={shortcutError}>
          atalho?
        </span>
      ) : (
        <span className="hp__fetch" title="Último fetch">
          {vertical
            ? timeAgo(health.lastFetch).replace("há ", "")
            : `fetch ${timeAgo(health.lastFetch)}`}
        </span>
      )}

      <button
        type="button"
        className={`hp__btn ${updateVersion ? "hp__btn--update" : ""}`}
        aria-label={
          updateVersion
            ? `Abrir o dev-bar: atualização ${updateVersion} pronta`
            : "Abrir o dev-bar (repositórios e configurações)"
        }
        title={updateVersion ? `Atualização ${updateVersion} pronta` : "Abrir o dev-bar"}
        onClick={(e) => {
          e.stopPropagation();
          onSettings();
        }}
      >
        <Settings size={14} aria-hidden="true" />
      </button>

      <button
        type="button"
        className="hp__sync"
        aria-label="Sincronizar todos"
        title="Sincronizar todos: fetch em todos e pull só nos repos limpos na branch padrão"
        onClick={(e) => {
          e.stopPropagation();
          onSync();
        }}
      >
        <RefreshCw size={14} aria-hidden="true" />
      </button>

      {!vertical && openButton}
    </div>
  );
}
