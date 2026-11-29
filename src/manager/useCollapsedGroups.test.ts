import { describe, expect, it } from "vitest";
import { parseCollapsed } from "./useCollapsedGroups";

describe("parseCollapsed", () => {
  it("lê os grupos fechados", () => {
    expect(parseCollapsed('[1,"none",3]')).toEqual([1, "none", 3]);
  });

  it("ignora valores inválidos", () => {
    expect(parseCollapsed(null)).toEqual([]);
    expect(parseCollapsed("não é json")).toEqual([]);
    expect(parseCollapsed('{"a":1}')).toEqual([]);
    expect(parseCollapsed('[1,"x",null,2.5]')).toEqual([1]);
  });
});
