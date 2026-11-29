import { describe, expect, it } from "vitest";
import { formatBytes } from "./bytes";

describe("formatBytes", () => {
  it("escolhe a unidade", () => {
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(1536)).toBe("2 KB");
    expect(formatBytes(350 * 1024 ** 2)).toBe("350 MB");
    expect(formatBytes(1.4 * 1024 ** 3)).toBe("1,4 GB");
  });

  it("não mostra 1024 de uma unidade", () => {
    expect(formatBytes(1024 ** 3 - 1)).toBe("1 GB");
  });
});
