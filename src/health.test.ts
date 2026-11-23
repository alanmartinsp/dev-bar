import { describe, expect, it } from "vitest";
import type { StoredStatus } from "./api";
import { categoryOf, computeHealth } from "./health";

const status = (repo_id: number, extra: Partial<StoredStatus> = {}): StoredStatus => ({
  repo_id,
  branch: "main",
  behind: 0,
  dirty_files: 0,
  state: "em_dia",
  last_commit: null,
  error: null,
  fetched_at: null,
  ...extra,
});

describe("categoryOf", () => {
  it("separa os grupos da pílula", () => {
    expect(categoryOf(status(1))).toBe("ok");
    expect(categoryOf(status(1, { state: "atras", behind: 3 }))).toBe("atras");
    expect(categoryOf(status(1, { state: "alterado", dirty_files: 2 }))).toBe("alterado");
    expect(categoryOf(status(1, { state: "conflito" }))).toBe("problema");
    expect(categoryOf(status(1, { state: "rebase" }))).toBe("problema");
    expect(categoryOf(status(1, { error: "fetch falhou" }))).toBe("problema");
    expect(categoryOf(null)).toBeNull();
  });
});

describe("computeHealth", () => {
  it("conta só repos cadastrados e acha o último fetch", () => {
    const health = computeHealth(
      [
        status(1, { fetched_at: "2026-11-23T10:00:00Z" }),
        status(2, { state: "atras", behind: 5, fetched_at: "2026-11-23T12:00:00Z" }),
        status(3, { state: "alterado", dirty_files: 1 }),
        status(99, { state: "conflito" }),
      ],
      [1, 2, 3, 4],
    );
    expect(health).toEqual({
      ok: 1,
      atras: 1,
      alterado: 1,
      problema: 0,
      total: 4,
      lastFetch: "2026-11-23T12:00:00Z",
    });
  });
});
