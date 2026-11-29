import { describe, expect, it } from "vitest";
import { pageOf, providerOf } from "./provider";

const of = (remote_url: string | null, page_url: string | null = null) =>
  providerOf({ remote_url, page_url });

describe("providerOf", () => {
  it("reconhece cada serviço por https e ssh", () => {
    expect(of("https://github.com/org/repo.git")).toBe("github");
    expect(of("git@github.com:org/repo.git")).toBe("github");
    expect(of("https://alan@bitbucket.org/time/repo.git")).toBe("bitbucket");
    expect(of("ssh://git@bitbucket.empresa.com:7999/time/repo.git")).toBe("bitbucket");
    expect(of("git@ssh.dev.azure.com:v3/org/proj/repo")).toBe("azure");
    expect(of("https://org@dev.azure.com/org/proj/_git/repo")).toBe("azure");
    expect(of("https://org.visualstudio.com/proj/_git/repo")).toBe("azure");
  });

  it("olha só o host, não o nome do repo", () => {
    expect(of("https://github.com/org/bitbucket-tools")).toBe("github");
    expect(of("https://gitlab.com/org/github")).toBeNull();
    expect(of("C:\\repos\\github.git")).toBeNull();
    expect(of(null)).toBeNull();
  });

  it("prefere o link da página e cai no remoto se ele não disser", () => {
    expect(of("git@github.com:o/r.git", "https://bitbucket.org/o/r")).toBe("bitbucket");
    expect(of("git@bitbucket.org:o/r.git", "https://git.empresa.com/o/r")).toBe("bitbucket");
  });
});

describe("pageOf", () => {
  it("usa o link do usuário ou o derivado do remoto", () => {
    expect(pageOf({ page_url: "https://a.b/c", default_page_url: "https://x.y/z" })).toBe(
      "https://a.b/c",
    );
    expect(pageOf({ page_url: null, default_page_url: "https://x.y/z" })).toBe("https://x.y/z");
    expect(pageOf({ page_url: null, default_page_url: null })).toBeNull();
  });
});
