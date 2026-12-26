import { describe, expect, it } from "vitest";
import { shortcutHint } from "@/lib/shortcutHint";

const REGISTRY = [
  { id: "leader", keys: "ctrl+space" },
  { id: "open-files", keys: "leader shift+f" },
  { id: "expand-zen", keys: "leader 0" },
  { id: "toggle-plan", keys: "ctrl+shift+p" },
  { id: "command-palette", keys: "ctrl+k" },
  { id: "palette-only", keys: "" },
];

describe("shortcutHint", () => {
  it.each([
    { name: "a default chord", id: "open-files", overrides: {}, hint: "Ctrl+Space Shift+F" },
    { name: "a default combo", id: "toggle-plan", overrides: {}, hint: "Ctrl+Shift+P" },
    { name: "a chord after the leader is rebound", id: "expand-zen", overrides: { leader: "ctrl+." }, hint: "Ctrl+. 0" },
    { name: "a rebound continuation", id: "open-files", overrides: { "open-files": "leader g" }, hint: "Ctrl+Space G" },
    { name: "a chord rebound to a plain combo", id: "open-files", overrides: { leader: "ctrl+.", "open-files": "ctrl+alt+f" }, hint: "Ctrl+Alt+F" },
    { name: "the leader itself", id: "leader", overrides: { leader: "ctrl+." }, hint: "Ctrl+." },
    { name: "a locked shortcut with a stray override", id: "command-palette", overrides: { "command-palette": "ctrl+j" }, hint: "Ctrl+K" },
    { name: "an action without a binding", id: "palette-only", overrides: {}, hint: null },
    { name: "an unknown action", id: "nope", overrides: {}, hint: null },
  ])("shows the effective binding for $name", ({ id, overrides, hint }) => {
    expect(shortcutHint(id, REGISTRY, overrides as Record<string, string>)).toBe(hint);
  });
});
