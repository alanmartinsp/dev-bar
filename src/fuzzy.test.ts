import { describe, expect, it } from "vitest";
import { fuzzyFilter, fuzzyScore } from "./fuzzy";

const repos = [
  { name: "datalake-ingestion", group: "Data Lake" },
  { name: "glue-jobs", group: "Data Lake" },
  { name: "heartbeat-lambda", group: "Data Lake" },
  { name: "crm-api", group: "CRM" },
  { name: "crm-sync", group: "CRM" },
  { name: "crm-web", group: "CRM" },
  { name: "shared-libs", group: "Plataforma" },
  { name: "auth-service", group: "Plataforma" },
];
const names = (query: string) => fuzzyFilter(repos, query, (r) => r).map((r) => r.name);

describe("fuzzyScore", () => {
  it("não casa quando falta uma letra", () => {
    expect(fuzzyScore("xyz", "crm-api")).toBeNull();
  });

  it("trecho contínuo vale mais que letras soltas", () => {
    expect(fuzzyScore("api", "crm-api")!).toBeGreaterThan(fuzzyScore("api", "a-p-i-x")!);
  });
});

describe("fuzzyFilter", () => {
  it("heart encontra heartbeat-lambda", () => {
    expect(names("heart")[0]).toBe("heartbeat-lambda");
  });

  it("crm encontra todos os repos do grupo CRM", () => {
    expect(names("crm").slice(0, 3).sort()).toEqual(["crm-api", "crm-sync", "crm-web"]);
  });

  it("busca pelo nome do grupo", () => {
    expect(names("plataforma").sort()).toEqual(["auth-service", "shared-libs"]);
  });

  it("letras soltas na ordem", () => {
    expect(names("crmapi")[0]).toBe("crm-api");
  });

  it("busca vazia devolve tudo na ordem original", () => {
    expect(names("")).toEqual(repos.map((r) => r.name));
  });
});
