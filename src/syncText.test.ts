import { describe, expect, it } from "vitest";
import type { SyncSummary } from "./api";
import { outcomeLine, summaryLine } from "./syncText";

const summary = (updated: number, needs_you: number, errors = 0): SyncSummary => ({
  updated,
  up_to_date: 0,
  needs_you,
  errors,
  items: [],
});

describe("summaryLine", () => {
  it("frase do PRD", () => {
    expect(summaryLine(summary(4, 3))).toBe("4 repos atualizados, 3 precisam de você");
  });

  it("singular", () => {
    expect(summaryLine(summary(1, 1))).toBe("1 repo atualizado, 1 precisa de você");
  });

  it("nada mudou", () => {
    expect(summaryLine(summary(0, 0))).toBe("Tudo em dia");
  });
});

describe("outcomeLine", () => {
  it("descreve cada resultado", () => {
    expect(outcomeLine({ kind: "updated", commits: 1 })).toContain("1 commit trazido");
    expect(outcomeLine({ kind: "updated", commits: 3 })).toContain("3 commits trazidos");
    expect(outcomeLine({ kind: "up_to_date" })).toContain("em dia");
    expect(outcomeLine({ kind: "needs_you", reason: "divergiu" })).toContain("divergiu");
    expect(outcomeLine({ kind: "error", message: "sem rede" })).toContain("sem rede");
  });
});
