import { describe, expect, it } from "vitest";
import { CLICKUP_VERBS } from "@/lib/clickupVerbs";
import { clickupHints } from "@/lib/clickupHints";
import { LINEAR_VERBS } from "@/lib/linearVerbs";
import { linearHints } from "@/lib/linearHints";

const NAV_HINTS = [
  { keys: ["arrowup", "arrowdown"], label: "move" },
  { keys: ["enter"], label: "open" },
];

const verbKeys = (verbs: readonly { key: string }[]) => verbs.map((v) => v.key);

describe.each([
  ["linear", LINEAR_VERBS],
  ["clickup", CLICKUP_VERBS],
])("%s verb map", (_name, verbs) => {
  it("derives every code from its key", () => {
    for (const verb of verbs) {
      expect(verb.code).toBe("Key" + verb.key.toUpperCase());
    }
  });

  it("has non-empty English labels", () => {
    for (const verb of verbs) {
      expect(verb.label).toMatch(/^[A-Za-z][A-Za-z ()/-]*$/);
    }
  });
});

describe("verb order", () => {
  it("lists the Linear verbs T S W P B R C O", () => {
    expect(verbKeys(LINEAR_VERBS).map((k) => k.toLowerCase())).toEqual([
      "t", "s", "w", "p", "b", "r", "c", "o",
    ]);
  });

  it("lists the ClickUp verbs T S W P B R C O", () => {
    expect(verbKeys(CLICKUP_VERBS).map((k) => k.toLowerCase())).toEqual([
      "t", "s", "w", "p", "b", "r", "c", "o",
    ]);
  });
});

describe("clickupHints", () => {
  it("equals the nav keys plus every verb in order", () => {
    const hints = clickupHints();
    expect(hints.slice(0, 2)).toEqual(NAV_HINTS);
    expect(hints.slice(2).map((h) => h.keys)).toEqual(CLICKUP_VERBS.map((v) => [v.key]));
    expect(hints).toHaveLength(2 + CLICKUP_VERBS.length);
  });

  it("labels each verb hint with the verb label", () => {
    expect(clickupHints().slice(2).map((h) => h.label)).toEqual(CLICKUP_VERBS.map((v) => v.label));
  });
});

describe("linearHints", () => {
  it("equals the nav keys, the verbs without O, then V", () => {
    const hints = linearHints();
    const verbs = LINEAR_VERBS.filter((v) => v.key.toLowerCase() !== "o");
    expect(hints.slice(0, 2)).toEqual(NAV_HINTS);
    expect(hints.slice(2, 2 + verbs.length).map((h) => h.keys)).toEqual(verbs.map((v) => [v.key]));
    expect(hints).toHaveLength(2 + verbs.length + 1);
  });

  it("labels each verb hint with the verb label", () => {
    const verbs = LINEAR_VERBS.filter((v) => v.key.toLowerCase() !== "o");
    expect(linearHints().slice(2, 2 + verbs.length).map((h) => h.label)).toEqual(
      verbs.map((v) => v.label),
    );
  });

  it("omits O and ends with V for vault", () => {
    const hints = linearHints();
    expect(hints.some((h) => h.keys.join("").toLowerCase() === "o")).toBe(false);
    const last = hints[hints.length - 1];
    expect(last.keys.map((k) => k.toLowerCase())).toEqual(["v"]);
    expect(last.label.toLowerCase()).toContain("vault");
  });
});
