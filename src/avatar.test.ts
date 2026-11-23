import { describe, expect, it } from "vitest";
import { avatarColors, initials } from "./avatar";

describe("initials", () => {
  it("usa a primeira letra das duas primeiras palavras", () => {
    expect(initials("my-finance-app")).toBe("MF");
    expect(initials("dev-bar")).toBe("DB");
    expect(initials("heartbeat_lambda")).toBe("HL");
  });

  it("nome de uma palavra usa as duas primeiras letras", () => {
    expect(initials("glue")).toBe("GL");
  });
});

describe("avatarColors", () => {
  it("é estável e muda entre projetos", () => {
    expect(avatarColors("crm-api")).toEqual(avatarColors("crm-api"));
    expect(avatarColors("crm-api")).not.toEqual(avatarColors("crm-web"));
  });
});
