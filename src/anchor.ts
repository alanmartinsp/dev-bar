/** Borda da tela onde a ilha fica (`island.position`). */
export type Anchor = "top" | "right" | "bottom" | "left";

const ANCHORS: Anchor[] = ["top", "right", "bottom", "left"];

/** Lê a borda da configuração; valores desconhecidos voltam para o topo. */
export const parseAnchor = (value: string | undefined): Anchor =>
  ANCHORS.find((a) => a === value) ?? "top";

/** Laterais deixam a pílula vertical. */
export const isVertical = (anchor: Anchor) => anchor === "left" || anchor === "right";
