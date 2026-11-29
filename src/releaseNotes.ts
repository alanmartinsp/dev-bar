/** Pedaço de texto das notas; `strong` veio entre `**`. */
export type Span = { text: string; strong: boolean };
export type Block = { kind: "heading" | "item" | "text"; spans: Span[] };

function spansOf(line: string): Span[] {
  // Links viram só o texto e crases somem: as notas não têm nada clicável.
  const plain = line.replace(/\[([^\]]+)\]\([^)]*\)/g, "$1").replace(/`/g, "");
  return plain
    .split("**")
    .map((text, i) => ({ text, strong: i % 2 === 1 }))
    .filter((s) => s.text !== "");
}

/**
 * Lê o pouco de Markdown usado nas notas (títulos, listas e negrito) como
 * dados. Nada vira HTML, então o conteúdo das notas não executa no app.
 */
export function parseNotes(text: string): Block[] {
  return text
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line !== "")
    .map((line) => {
      const heading = /^#{1,6}\s+(.*)$/.exec(line);
      if (heading) return { kind: "heading", spans: spansOf(heading[1]) };
      const item = /^[-*]\s+(.*)$/.exec(line);
      if (item) return { kind: "item", spans: spansOf(item[1]) };
      return { kind: "text", spans: spansOf(line) };
    });
}
