import { describe, it, expect } from "vitest";
import {
  parseKeys,
  isChord,
  chordContinuation,
  parseChord,
  comboSignature,
  validateCombo,
  formatKeyParts,
  eventToKeys,
  canonicalKeys,
} from "@/lib/keymap";

describe("parseKeys", () => {
  it("parses plain combos", () => {
    expect(parseKeys("ctrl+shift+b")).toEqual({ ctrl: true, shift: true, alt: false, code: "KeyB" });
    expect(parseKeys("alt+p")).toEqual({ ctrl: false, shift: false, alt: true, code: "KeyP" });
  });

  it("returns null for chord strings", () => {
    expect(parseKeys("leader n")).toBeNull();
    expect(parseKeys("leader shift+w")).toBeNull();
  });

  it("returns null for the palette-only sentinel", () => {
    expect(parseKeys("")).toBeNull();
  });

  it("parses the space token to code Space", () => {
    expect(parseKeys("ctrl+space")).toEqual({ ctrl: true, shift: false, alt: false, code: "Space" });
  });
});

describe("chord helpers", () => {
  it("isChord detects the leader prefix", () => {
    expect(isChord("leader n")).toBe(true);
    expect(isChord("leader .")).toBe(true);
    expect(isChord("leader 0")).toBe(true);
    expect(isChord("ctrl+shift+o")).toBe(false);
    expect(isChord("")).toBe(false);
  });

  it("chordContinuation extracts the combo after the prefix", () => {
    expect(chordContinuation("leader n")).toBe("n");
    expect(chordContinuation("leader shift+w")).toBe("shift+w");
    expect(chordContinuation("ctrl+shift+o")).toBeNull();
  });

  it("parseChord parses the continuation as a plain combo", () => {
    expect(parseChord("leader n")).toEqual({ ctrl: false, shift: false, alt: false, code: "KeyN" });
    expect(parseChord("leader shift+w")).toEqual({ ctrl: false, shift: true, alt: false, code: "KeyW" });
    expect(parseChord("ctrl+shift+o")).toBeNull();
  });
});

describe("comboSignature", () => {
  it("keeps plain combo format unchanged", () => {
    expect(comboSignature("ctrl+shift+b")).toBe("cs:KeyB");
  });

  it("namespaces chord signatures under L:", () => {
    expect(comboSignature("leader o")).toBe("L::KeyO");
  });

  it("does not collide global and chord signatures sharing a key", () => {
    expect(comboSignature("ctrl+shift+o")).not.toBe(comboSignature("leader o"));
  });

  it("collides two identical chords", () => {
    expect(comboSignature("leader w")).toBe(comboSignature("leader w"));
  });

  it("does not collide leader shift+w with leader w", () => {
    expect(comboSignature("leader shift+w")).not.toBe(comboSignature("leader w"));
  });

  it("returns null for unparseable or palette-only combos", () => {
    expect(comboSignature("")).toBeNull();
    expect(comboSignature("ctrl+}")).toBeNull();
  });
});

describe("validateCombo", () => {
  const effective = [
    { id: "ship-session", keys: "ctrl+shift+enter" },
    { id: "obsidian-panel", keys: "ctrl+shift+o" },
    { id: "new-session", keys: "leader n" },
  ];

  it("rejects a bare-letter global combo", () => {
    const result = validateCombo("g", "some-id", effective);
    expect(result.ok).toBe(false);
  });

  it("accepts a bare-letter leader continuation", () => {
    const result = validateCombo("leader g", "some-id", effective);
    expect(result.ok).toBe(true);
  });

  it("accepts a shift+key leader continuation", () => {
    const result = validateCombo("leader shift+w", "some-id", effective);
    expect(result.ok).toBe(true);
  });

  it("rejects ctrl in a leader continuation", () => {
    const result = validateCombo("leader ctrl+p", "some-id", effective);
    expect(result.ok).toBe(false);
    expect(result.reason).toMatch(/Ctrl\/Alt/);
  });

  it("rejects bare . as a leader continuation (raw-mode sentinel)", () => {
    const result = validateCombo("leader .", "some-id", effective);
    expect(result.ok).toBe(false);
    expect(result.reason).toMatch(/raw mode/);
  });

  it("rejects the reserved combo globally", () => {
    const result = validateCombo("ctrl+shift+u", "some-id", effective);
    expect(result.ok).toBe(false);
    expect(result.reason).toMatch(/Reserved/);
    expect(result.reason).toMatch(/IBus/);
  });

  it("rejects declared DE bans with their reason", () => {
    const result = validateCombo("ctrl+alt+t", "some-id", effective);
    expect(result.ok).toBe(false);
    expect(result.reason).toMatch(/GNOME open-terminal/);
  });

  it("does not apply the reserved check inside the leader namespace", () => {
    const result = validateCombo("leader u", "some-id", effective);
    expect(result.ok).toBe(true);
  });

  it("flags a collision within the leader namespace", () => {
    const result = validateCombo("leader n", "other-id", effective);
    expect(result.ok).toBe(false);
    expect(result.reason).toMatch(/new-session/);
  });

  it("does not flag a leader continuation colliding with a same-key global combo", () => {
    const result = validateCombo("leader o", "some-id", effective);
    expect(result.ok).toBe(true);
  });
});

describe("formatKeyParts", () => {
  it("renders the space token as Space", () => {
    expect(formatKeyParts("ctrl+space")).toEqual(["Ctrl", "Space"]);
  });
});

describe("ctrl+{ token (key right of Ñ)", () => {
  it("parses to ctrl only on code Quote", () => {
    expect(parseKeys("ctrl+{")).toEqual({ ctrl: true, shift: false, alt: false, code: "Quote" });
  });

  it("has a stable combo signature", () => {
    expect(comboSignature("ctrl+{")).toBe("c:Quote");
  });

  it("is accepted by validateCombo", () => {
    expect(validateCombo("ctrl+{", "focus-panel", [{ id: "focus-panel", keys: "ctrl+{" }])).toEqual({ ok: true });
  });

  it("accepts ctrl+shift+j as a rebind of focus-panel", () => {
    expect(validateCombo("ctrl+shift+j", "focus-panel", [{ id: "focus-panel", keys: "ctrl+{" }])).toEqual({ ok: true });
  });

  it("records ctrl+{ when Ctrl and the Quote key are captured", () => {
    const e = { key: "{", code: "Quote", ctrlKey: true, shiftKey: false, altKey: false } as KeyboardEvent;
    expect(eventToKeys(e)).toBe("ctrl+{");
  });

  it("renders as Ctrl and {", () => {
    expect(formatKeyParts("ctrl+{")).toEqual(["Ctrl", "{"]);
  });
});

describe("validateCombo failure details", () => {
  const effective = [
    { id: "open-git", keys: "leader g" },
    { id: "open-files", keys: "leader shift+f" },
  ];

  it("names the holder of a colliding leader continuation", () => {
    const result = validateCombo("leader g", "open-files", effective);
    expect(result).toMatchObject({ ok: false, kind: "collision", clashId: "open-git" });
    expect(result.reason).toContain("open-git");
  });

  it("flags a bare global key as invalid", () => {
    expect(validateCombo("g", "open-git", effective)).toMatchObject({ ok: false, kind: "invalid" });
  });

  it("flags an OS-reserved combo as reserved", () => {
    expect(validateCombo("ctrl+alt+t", "open-git", effective)).toMatchObject({ ok: false, kind: "reserved" });
  });

  it("keeps the existing reason strings", () => {
    expect(validateCombo("g", "open-git", effective).reason).toBe(
      "Use Ctrl or Alt — bare or Shift-only combos would interfere with typing in the terminal.",
    );
    expect(validateCombo("ctrl+alt+t", "open-git", effective).reason).toBe(
      "Reserved by the system (GNOME open-terminal). Choose another combo.",
    );
    expect(validateCombo("leader g", "open-files", effective).reason).toBe(
      'Already bound to "open-git". Pick a free combo or rebind that one first.',
    );
  });

  it("returns exactly { ok: true } for a valid combo", () => {
    expect(validateCombo("ctrl+alt+y", "open-git", effective)).toEqual({ ok: true });
    expect(validateCombo("leader y", "open-git", effective)).toEqual({ ok: true });
  });
});

describe("canonicalKeys", () => {
  it("re-emits modifiers in the order eventToKeys produces", () => {
    expect(canonicalKeys("alt+ctrl+g")).toBe("ctrl+alt+g");
    expect(canonicalKeys("alt+shift+ctrl+g")).toBe("ctrl+shift+alt+g");
  });

  it("lowercases mixed case", () => {
    expect(canonicalKeys("Ctrl+Shift+G")).toBe("ctrl+shift+g");
  });

  it("canonicalizes the continuation of a chord", () => {
    expect(canonicalKeys("Leader Shift+F")).toBe("leader shift+f");
    expect(canonicalKeys("leader g")).toBe("leader g");
  });

  it("returns null for a combo that does not parse", () => {
    expect(canonicalKeys("ctrl+")).toBeNull();
    expect(canonicalKeys("")).toBeNull();
  });

  it("agrees with comboSignature on the canonical form", () => {
    expect(comboSignature(canonicalKeys("alt+ctrl+g") ?? "")).toBe(comboSignature("alt+ctrl+g"));
  });
});
