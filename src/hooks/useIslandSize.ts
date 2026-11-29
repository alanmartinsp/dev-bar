import { useLayoutEffect, type RefObject } from "react";
import { invoke } from "@tauri-apps/api/core";

/**
 * Mantém a janela da barra do tamanho exato do elemento observado.
 *
 * Os tamanhos em CSS px já são pixels lógicos; o núcleo converte para a
 * escala do monitor. Sem área transparente sobrando, os cliques ao lado da
 * barra chegam às janelas de baixo.
 */
export function useIslandSize(ref: RefObject<HTMLElement | null>) {
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;

    let last = "";
    const report = () => {
      const width = Math.ceil(el.offsetWidth);
      const height = Math.ceil(el.offsetHeight);
      const key = `${width}x${height}`;
      if (width === 0 || height === 0 || key === last) return;
      last = key;
      invoke("set_island_size", { size: { width, height } }).catch((err) =>
        console.error("set_island_size falhou", err),
      );
    };

    report();
    const observer = new ResizeObserver(report);
    observer.observe(el);
    return () => observer.disconnect();
  }, [ref]);
}
