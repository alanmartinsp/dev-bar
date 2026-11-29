import { describe, expect, it } from "vitest";
import { parseNotes } from "./releaseNotes";

describe("parseNotes", () => {
  it("separa títulos, itens e textos", () => {
    expect(parseNotes("### Novo\n\n- um\n* dois\ntexto").map((b) => b.kind)).toEqual([
      "heading",
      "item",
      "item",
      "text",
    ]);
  });

  it("lê o negrito", () => {
    expect(parseNotes("- **Barra**: nova")[0].spans).toEqual([
      { text: "Barra", strong: true },
      { text: ": nova", strong: false },
    ]);
  });

  it("links e crases viram texto", () => {
    const [block] = parseNotes("veja [aqui](https://exemplo.com) com `Ctrl+K`");
    expect(block.spans).toEqual([{ text: "veja aqui com Ctrl+K", strong: false }]);
  });

  it("HTML continua sendo texto", () => {
    expect(parseNotes("<img src=x onerror=alert(1)>")[0].spans[0].text).toContain("<img");
  });
});
