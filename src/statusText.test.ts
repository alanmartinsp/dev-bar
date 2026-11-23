import { describe, expect, it } from "vitest";
import type { StoredStatus } from "./api";
import { statusText, timeAgo } from "./statusText";

const base: StoredStatus = {
  repo_id: 1,
  branch: "master",
  behind: 0,
  dirty_files: 0,
  state: "em_dia",
  last_commit: null,
  error: null,
  fetched_at: null,
};

describe("statusText", () => {
  it("mostra os 5 status com texto, não só cor", () => {
    expect(statusText(base, "master").short).toBe("✓ em dia");
    expect(statusText({ ...base, state: "atras", behind: 12 }, "master")).toEqual({
      short: "↓12",
      long: "12 commits atrás da master",
      tone: "warn",
    });
    expect(statusText({ ...base, state: "alterado", dirty_files: 1 }, "main").short).toBe(
      "● 1 alterado",
    );
    expect(statusText({ ...base, state: "rebase" }, "main").short).toBe("⟳ rebase");
    expect(statusText({ ...base, state: "conflito" }, "main").short).toBe("⚠ conflito");
  });

  it("resume erros em poucas palavras", () => {
    const err = (error: string) => statusText({ ...base, error }, "main").short;
    expect(err("fetch falhou: timeout")).toBe("⚠ remoto inacessível");
    expect(err("a pasta do repositório não existe mais")).toBe("⚠ pasta não encontrada");
  });

  it("sem status ainda", () => {
    expect(statusText(null, "main").tone).toBe("muted");
  });
});

describe("timeAgo", () => {
  const now = new Date("2026-11-23T12:00:00Z").getTime();
  it("formata intervalos", () => {
    expect(timeAgo("2026-11-23T11:59:40Z", now)).toBe("agora");
    expect(timeAgo("2026-11-23T11:45:00Z", now)).toBe("há 15 min");
    expect(timeAgo("2026-11-23T10:00:00Z", now)).toBe("há 2 h");
    expect(timeAgo("2026-11-19T12:00:00Z", now)).toBe("há 4 dias");
    expect(timeAgo(null, now)).toBe("nunca");
  });
});
