import { describe, expect, it } from "vitest";
import { isVertical, parseAnchor } from "./anchor";

describe("parseAnchor", () => {
  it("aceita as quatro bordas", () => {
    expect(parseAnchor("bottom")).toBe("bottom");
    expect(parseAnchor("left")).toBe("left");
  });

  it("volta para o topo sem valor ou com valor desconhecido", () => {
    expect(parseAnchor(undefined)).toBe("top");
    expect(parseAnchor("center")).toBe("top");
  });

  it("só as laterais são verticais", () => {
    expect(isVertical("left")).toBe(true);
    expect(isVertical("right")).toBe(true);
    expect(isVertical("bottom")).toBe(false);
  });
});
