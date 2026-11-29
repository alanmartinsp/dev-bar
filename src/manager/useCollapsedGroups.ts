import { useState } from "react";

const STORAGE_KEY = "manager.collapsed-groups";

/** Grupo da lista: o id, ou "none" para os repos sem grupo. */
export type GroupKey = number | "none";

/** Lê o que foi salvo; qualquer valor inválido vira "tudo aberto". */
export function parseCollapsed(raw: string | null): GroupKey[] {
  try {
    const list: unknown = JSON.parse(raw ?? "[]");
    if (!Array.isArray(list)) return [];
    return list.filter((k): k is GroupKey => k === "none" || Number.isInteger(k));
  } catch {
    return [];
  }
}

/** Grupos fechados na lista de repositórios, lembrados entre aberturas. */
export function useCollapsedGroups() {
  const [collapsed, setCollapsed] = useState(
    () => new Set(parseCollapsed(localStorage.getItem(STORAGE_KEY))),
  );

  const set = (key: GroupKey, closed: boolean) => {
    const next = new Set(collapsed);
    if (closed) next.add(key);
    else next.delete(key);
    localStorage.setItem(STORAGE_KEY, JSON.stringify([...next]));
    setCollapsed(next);
  };

  return {
    isCollapsed: (key: GroupKey) => collapsed.has(key),
    toggle: (key: GroupKey) => set(key, !collapsed.has(key)),
    /** Esquece um grupo removido (o id pode ser reaproveitado por outro). */
    forget: (key: GroupKey) => set(key, false),
  };
}
