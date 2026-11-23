import { describe, expect, it } from "vitest";
import { displayShortcut, shortcutFromEvent } from "./shortcutText";

const key = (
  code: string,
  mods: Partial<Record<"ctrl" | "alt" | "shift" | "meta", boolean>> = {},
) => ({
  key: code.replace(/^Key|^Digit/, ""),
  code,
  ctrlKey: !!mods.ctrl,
  altKey: !!mods.alt,
  shiftKey: !!mods.shift,
  metaKey: !!mods.meta,
});

describe("shortcutFromEvent", () => {
  it("monta o texto do atalho", () => {
    expect(shortcutFromEvent(key("KeyJ", { ctrl: true, alt: true }))).toBe("Ctrl+Alt+J");
    expect(shortcutFromEvent(key("Space", { ctrl: true, shift: true }))).toBe("Ctrl+Shift+Space");
    expect(shortcutFromEvent(key("Digit1", { alt: true }))).toBe("Alt+1");
    expect(shortcutFromEvent(key("KeyK", { meta: true }))).toBe("Super+K");
  });

  it("espera a tecla principal", () => {
    expect(shortcutFromEvent({ ...key("ControlLeft", { ctrl: true }), key: "Control" })).toBeNull();
  });
});

describe("displayShortcut", () => {
  it("usa nomes em português", () => {
    expect(displayShortcut("Ctrl+Alt+Space")).toBe("Ctrl+Alt+Espaço");
    expect(displayShortcut("Super+K")).toBe("Win+K");
  });
});
