// @vitest-environment happy-dom
import { act, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", async () => (await import("@/test/agentPickerBackend")).mockTauri());

import {
  createWorld,
  deferred,
  hit,
  issue,
  pickIssue,
  pickNote,
  settle,
  type WorldOptions,
} from "@/test/agentPickerWorld";
import { calls, callsOf } from "@/test/agentPickerBackend";

const NOTES: WorldOptions["search"] = (text) =>
  text === "alp" ? [hit("/vault/Projects/Alpha.md")] : text === "bet" ? [hit("/vault/Beta.md")] : [];

const STORES = ["pin_vault_note", "linear_bind_issue"];
const stored = () => calls.filter((c) => STORES.includes(c.cmd)).map((c) => c.args.path ?? c.args.issueId);

async function pickAll(world: ReturnType<typeof createWorld>) {
  await world.openPicker();
  await pickNote(world.user, "alp", /Alpha/);
  await pickNote(world.user, "bet", /Beta/);
  await pickIssue(world.user, "FRI-101", /FRI-101/);
  // The issue search is empty after a pick, so this Enter creates the session.
  await world.user.keyboard("{Enter}");
  await settle();
}

describe("storing the picks of a new session", () => {
  it("Picks are stored before the session opens", async () => {
    const alpha = deferred<string[]>();
    const beta = deferred<string[]>();
    const bind = deferred<void>();
    const world = createWorld({
      search: NOTES,
      issues: [issue(101, "Fix login", "iss-1")],
      defaultPins: ["/vault/Std.md"],
      commands: {
        pin_vault_note: (args) => (args.path === "/vault/Beta.md" ? beta.promise : alpha.promise),
        linear_bind_issue: () => bind.promise,
      },
    });
    await pickAll(world);

    expect(stored()).toEqual(["/vault/Projects/Alpha.md"]);
    expect(world.openedSession()).toBeUndefined();

    await act(async () => alpha.resolve(["/vault/Std.md", "/vault/Projects/Alpha.md"]));
    await settle();
    expect(stored()).toEqual(["/vault/Projects/Alpha.md", "/vault/Beta.md"]);
    expect(world.openedSession()).toBeUndefined();

    await act(async () =>
      beta.resolve(["/vault/Std.md", "/vault/Projects/Alpha.md", "/vault/Beta.md"]),
    );
    await settle();
    expect(stored()).toEqual(["/vault/Projects/Alpha.md", "/vault/Beta.md", "iss-1"]);
    expect(world.openedSession()).toBeUndefined();
    expect(world.activeSessionId()).not.toBe(world.sessionId);

    await act(async () => bind.resolve());

    await waitFor(() => expect(world.openedSession()).toBeDefined());
    expect(world.openedSession()!.pinned_note_paths).toEqual([
      "/vault/Std.md",
      "/vault/Projects/Alpha.md",
      "/vault/Beta.md",
    ]);
    expect(world.openedSession()!.active_linear_issue_id).toBe("iss-1");
    expect(world.activeSessionId()).toBe(world.sessionId);
    expect(callsOf("pin_vault_note")[0]).toEqual({
      sessionId: world.sessionId,
      path: "/vault/Projects/Alpha.md",
    });
    expect(callsOf("linear_bind_issue")).toEqual([{ sessionId: world.sessionId, issueId: "iss-1" }]);
    expect(calls.map((c) => c.cmd).filter((cmd) => cmd.startsWith("linear_"))).toEqual([
      "linear_bind_issue",
    ]);
    expect(calls.map((c) => c.cmd).filter((cmd) => /reinject|paste|submit/.test(cmd))).toEqual([]);
    expect(world.notices()).toEqual([]);
  });

  // Guard, passes today: catches a creation without picks that stores something or raises a notice.
  it("Creation without picks is unchanged", async () => {
    const world = createWorld();
    await world.openPicker();

    await world.user.keyboard("{Enter}");
    await settle();

    expect(world.panes()).toEqual([world.sessionId]);
    expect(stored()).toEqual([]);
    expect(world.openedSession()!.pinned_note_paths).toEqual([]);
    expect(world.openedSession()!.active_linear_issue_id).toBeNull();
    expect(world.notices()).toEqual([]);
  });

  it("A failed pick keeps the session and raises one notice", async () => {
    const world = createWorld({
      search: NOTES,
      issues: [issue(101, "Fix login")],
      commands: {
        pin_vault_note: (args) => {
          if (args.path === "/vault/Beta.md") return ["/vault/Beta.md"];
          throw "note is outside the configured vault";
        },
        linear_bind_issue: () => {
          throw "db lock poisoned";
        },
      },
    });
    await pickAll(world);

    expect(world.openedSession()).toBeDefined();
    expect(world.openedSession()!.pinned_note_paths).toEqual(["/vault/Beta.md"]);
    expect(world.openedSession()!.active_linear_issue_id).toBeNull();
    expect(world.activeSessionId()).toBe(world.sessionId);
    expect(world.notices().map(({ type, message, description }) => ({ type, message, description }))).toEqual([
      {
        type: "error",
        message: "Session created without some context",
        description: 'Note "Alpha": note is outside the configured vault · Issue FRI-101: db lock poisoned',
      },
    ]);
  });
});
