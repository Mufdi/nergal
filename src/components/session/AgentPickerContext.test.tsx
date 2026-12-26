// @vitest-environment happy-dom
import { act, screen } from "@testing-library/react";
import type { UserEvent } from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", async () => (await import("@/test/agentPickerBackend")).mockTauri());

import {
  CLAUDE,
  CODEX,
  chips,
  createWorld,
  deferred,
  hit,
  issue,
  issueSearch,
  notesSearch,
  option,
  options,
  pickIssue,
  pickNote,
  picker,
  queryIssueSearch,
  queryNotesSearch,
  searched,
  settle,
  type WorldOptions,
} from "@/test/agentPickerWorld";
import { callsOf } from "@/test/agentPickerBackend";

const NOTES: WorldOptions["search"] = (text) =>
  text === "alp" ? [hit("/vault/Projects/Alpha.md")] : text === "bet" ? [hit("/vault/Beta.md")] : [];
const ISSUES = [issue(101, "Fix login"), issue(102, "Add export")];

async function press(user: UserEvent, keys: string, times = 1) {
  for (let i = 0; i < times; i += 1) await user.keyboard(keys);
  await settle();
}

async function focusRemove(user: UserEvent, name: string) {
  for (let i = 0; i < 6; i += 1) {
    if (document.activeElement?.getAttribute("aria-label") === name) break;
    await user.tab({ shift: true });
  }
  await settle();
  expect(document.activeElement?.getAttribute("aria-label")).toBe(name);
}

const envShellCommands = () => screen.queryAllByPlaceholderText(/^pnpm dev/);

// Guards, all pass today: they catch the context rows changing how the picker already behaves.
describe("existing picker behaviour", () => {
  it("Keyboard flow", async () => {
    const world = createWorld({ agents: [CLAUDE, CODEX] });
    await world.openPicker();

    await press(world.user, "{ArrowRight}");
    expect(screen.queryByRole("button", { name: /Plan mode/ })).toBeNull();
    await press(world.user, "{ArrowLeft}");
    expect(screen.queryByRole("button", { name: /Plan mode/ })).not.toBeNull();
    await press(world.user, "{ArrowDown}");
    await press(world.user, " ");
    await press(world.user, "{Enter}");

    expect(callsOf("create_session")).toHaveLength(1);
    expect(callsOf("create_session")[0]).toMatchObject({
      agentId: "claude-code",
      launchOptions: { permission_preset: "plan" },
    });

    await world.openPicker();
    await press(world.user, "2");

    expect(callsOf("create_session")).toHaveLength(2);
    expect(callsOf("create_session")[1]).toMatchObject({ agentId: "codex" });
  });

  it("Options follow the selected agent", async () => {
    const world = createWorld();
    await world.openPicker();

    await world.user.click(screen.getByRole("button", { name: /Plan mode/ }));
    await world.user.click(screen.getByRole("button", { name: /^codex/ }));
    await press(world.user, "{Enter}");

    expect(callsOf("create_session")).toHaveLength(1);
    expect(callsOf("create_session")[0]).toMatchObject({ agentId: "codex", launchOptions: null });
  });

  it("Zero installed agents skips the modal", async () => {
    const world = createWorld({ agents: [] });

    await world.submitName("alpha");
    await settle();

    expect(callsOf("create_session")).toEqual([
      expect.objectContaining({ name: "alpha", agentId: null }),
    ]);
    expect(picker()).toBeNull();
  });
});

describe("context section", () => {
  it("Both context rows are offered", async () => {
    const world = createWorld({ vault: "/vault", linear: "ok" });
    await world.openPicker();

    const notes = await notesSearch();
    const linear = await issueSearch();
    const context = screen.getByText("Context", { exact: true });
    const shells = screen.getByText("Environment shells");

    expect(shells.compareDocumentPosition(context) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    for (const search of [notes, linear]) {
      expect(context.compareDocumentPosition(search) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    }
    expect(callsOf("get_obsidian_config")[0]).toEqual({ workspaceId: world.workspaceId });
  });

  it("Only the configured integration shows its row", async () => {
    const world = createWorld({ vault: "/vault", linear: "no_key" });
    await world.openPicker();

    expect(await notesSearch()).toBeTruthy();
    expect(screen.getByText("Context", { exact: true })).toBeTruthy();
    expect(queryIssueSearch()).toBeNull();
  });

  // Guard, passes today: catches a context row that takes a keyboard stop with nothing configured.
  it("No integration configured leaves the picker unchanged", async () => {
    const world = createWorld({ vault: null, linear: "no_key" });
    await world.openPicker();

    await press(world.user, "{ArrowDown}", 10);
    await press(world.user, "{Enter}");

    expect(screen.queryByText("Context", { exact: true })).toBeNull();
    expect(queryNotesSearch()).toBeNull();
    expect(queryIssueSearch()).toBeNull();
    expect(envShellCommands()).toHaveLength(1);
    expect(callsOf("create_session")).toHaveLength(0);
  });
});

describe("keyboard order", () => {
  it("Arrow keys reach the context searches after the add-shell row", async () => {
    const world = createWorld({ agents: [CLAUDE] });
    await world.openPicker();
    const notes = await notesSearch();
    const linear = await issueSearch();

    await press(world.user, "{ArrowDown}", 7);
    expect(document.activeElement).toBe(notes);
    await press(world.user, "{ArrowDown}");
    expect(document.activeElement).toBe(linear);
    await press(world.user, "{ArrowDown}");
    expect(document.activeElement).toBe(linear);
    await press(world.user, "{ArrowUp}", 2);
    await press(world.user, "{Enter}");

    expect(envShellCommands()).toHaveLength(1);
    expect(callsOf("create_session")).toHaveLength(0);
  });

  it("Typing in a clicked context search does not drive the picker", async () => {
    const world = createWorld({ agents: [CLAUDE, CODEX] });
    await world.openPicker();
    const linear = (await issueSearch()) as HTMLInputElement;

    await world.user.click(linear);
    await press(world.user, "fix 2 1");
    await press(world.user, "{ArrowLeft}");

    expect(linear.value).toBe("fix 2 1");
    expect(callsOf("create_session")).toHaveLength(0);
    expect(screen.queryByRole("button", { name: /Plan mode/ })).not.toBeNull();

    await world.user.clear(linear);
    await press(world.user, "{Enter}");

    expect(callsOf("create_session")).toEqual([
      expect.objectContaining({ agentId: "claude-code", launchOptions: null }),
    ]);
  });

  it("Focusing a remove button makes its row current", async () => {
    const world = createWorld({ search: NOTES });
    await world.openPicker();
    await pickNote(world.user, "alp", /Alpha/);
    const linear = await issueSearch();
    await world.user.click(linear);

    await focusRemove(world.user, "Remove Alpha");
    await press(world.user, "{ArrowDown}");

    expect(document.activeElement).toBe(linear);
  });

  it("A late notes search does not move the current row", async () => {
    const vault = deferred<string>();
    const world = createWorld({ vault: vault.promise });
    await world.openPicker();
    const linear = await issueSearch();
    await world.user.click(linear);
    expect(queryNotesSearch()).toBeNull();

    await act(async () => vault.resolve("/vault"));
    const notes = await notesSearch();
    await settle();

    expect(document.activeElement).toBe(linear);
    await press(world.user, "{ArrowUp}");
    expect(document.activeElement).toBe(notes);
  });

  it("Enter in an empty context search creates the session", async () => {
    const world = createWorld();
    await world.openPicker();
    await world.user.click(await notesSearch());

    await press(world.user, "{Enter}");

    expect(callsOf("create_session")).toHaveLength(1);
    expect(callsOf("pin_vault_note")).toHaveLength(0);
    expect(callsOf("linear_bind_issue")).toHaveLength(0);
    expect(world.panes()).toEqual([world.sessionId]);
  });

  it("Ctrl+Enter in a context search creates beside", async () => {
    const world = createWorld();
    await world.openPicker();
    await press(world.user, "{Enter}");
    expect(world.panes()).toEqual([world.sessionId]);
    await world.openPicker();
    await world.user.click(await issueSearch());

    await press(world.user, "{Control>}{Enter}{/Control}");

    expect(callsOf("create_session")).toHaveLength(2);
    // With one pane of room, only a creation placed beside raises this notice.
    expect(world.notices().map((n) => n.message)).toEqual(["No room for another pane"]);
  });
});

describe("picking", () => {
  it("Notes are picked with the keyboard", async () => {
    const world = createWorld({ search: NOTES });
    await world.openPicker();

    await pickNote(world.user, "alp", /Alpha/);
    await pickNote(world.user, "bet", /Beta/);
    await settle();

    expect(chips()).toEqual(["Alpha", "Beta"]);
    expect(picker()).not.toBeNull();
    expect(callsOf("create_session")).toHaveLength(0);
  });

  it("A second issue replaces the first", async () => {
    const world = createWorld({ issues: ISSUES });
    await world.openPicker();

    await pickIssue(world.user, "FRI-101", /FRI-101/);
    await pickIssue(world.user, "add exp", /Add export/);
    await settle();

    expect(chips()).toEqual(["FRI-102 Add export"]);
    expect(callsOf("create_session")).toHaveLength(0);
  });

  it("Enter with typed text and no result does nothing", async () => {
    const world = createWorld({ search: () => [] });
    await world.openPicker();
    await world.user.click(await notesSearch());
    await world.user.keyboard("zzz");
    await searched("zzz");

    await press(world.user, "{Enter}");

    expect(chips()).toEqual([]);
    expect(picker()).not.toBeNull();
    expect(callsOf("create_session")).toHaveLength(0);
  });
});

describe("current results", () => {
  it("Enter never picks a result of earlier text", async () => {
    const alpha = deferred<ReturnType<typeof hit>[]>();
    const world = createWorld({
      search: (text) => (text === "al" ? [hit("/vault/Almanac.md")] : alpha.promise),
    });
    await world.openPicker();
    await world.user.click(await notesSearch());
    await world.user.keyboard("al");
    await option(/Almanac/);

    await world.user.keyboard("pha");
    await press(world.user, "{Enter}");
    await searched("alpha");
    await press(world.user, "{Enter}");

    expect(chips()).toEqual([]);
    expect(callsOf("create_session")).toHaveLength(0);

    await act(async () => alpha.resolve([hit("/vault/Alpha.md")]));
    await option(/Alpha/);
    await press(world.user, "{Enter}");

    expect(chips()).toEqual(["Alpha"]);
  });

  it("A late result of cleared text never opens the list", async () => {
    const al = deferred<ReturnType<typeof hit>[]>();
    const world = createWorld({ search: () => al.promise });
    await world.openPicker();
    const notes = await notesSearch();
    await world.user.click(notes);
    await world.user.keyboard("al");
    await searched("al");

    await world.user.clear(notes);
    await act(async () => al.resolve([hit("/vault/Almanac.md")]));
    await settle();

    expect(options()).toEqual([]);
    expect(screen.queryByRole("listbox")).toBeNull();
    await press(world.user, "{Enter}");
    expect(callsOf("create_session")).toHaveLength(1);
    expect(callsOf("pin_vault_note")).toHaveLength(0);
  });

  it("An exact identifier is listed first", async () => {
    const recent = Array.from({ length: 10 }, (_, i) => issue(129 - i, `Task ${129 - i}`));
    const world = createWorld({ issues: [...recent, issue(12, "Old task")] });
    await world.openPicker();
    await world.user.click(await issueSearch());
    await world.user.keyboard("fri-12");
    await option(/Old task/);

    expect(options()[0].textContent).toContain("Old task");
    expect(options()[0].getAttribute("aria-selected")).toBe("true");
    await press(world.user, "{Enter}");

    expect(chips()).toHaveLength(1);
    expect(chips()[0]).toMatch(/^FRI-12\b/);
    expect(callsOf("create_session")).toHaveLength(0);
  });
});

describe("removing and closing", () => {
  it("Removing a pick with the keyboard does not create the session", async () => {
    const world = createWorld({ search: NOTES });
    await world.openPicker();
    await pickNote(world.user, "alp", /Alpha/);
    await focusRemove(world.user, "Remove Alpha");

    await press(world.user, "{Enter}");

    expect(chips()).toEqual([]);
    expect(document.activeElement).toBe(await notesSearch());
    expect(callsOf("create_session")).toHaveLength(0);

    await press(world.user, "{Enter}");

    expect(callsOf("create_session")).toHaveLength(1);
    expect(callsOf("pin_vault_note")).toHaveLength(0);
  });

  it("Escape closes an open result list before the picker", async () => {
    const world = createWorld({ issues: ISSUES });
    await world.openPicker();
    await world.user.click(await issueSearch());
    await world.user.keyboard("fix");
    await option(/FRI-101/);

    await press(world.user, "{Escape}");

    expect(options()).toEqual([]);
    expect(picker()).not.toBeNull();

    await press(world.user, "{Escape}");

    expect(picker()).toBeNull();
    expect(callsOf("create_session")).toHaveLength(0);
  });

  it("A reopened picker starts with no picks", async () => {
    const world = createWorld({ search: NOTES, issues: ISSUES });
    await world.openPicker();
    await pickNote(world.user, "alp", /Alpha/);
    await pickIssue(world.user, "FRI-101", /FRI-101/);
    await settle();
    expect(chips()).toEqual(["Alpha", "FRI-101 Fix login"]);

    await press(world.user, "{Escape}");
    expect(picker()).toBeNull();
    await world.openPicker();
    await notesSearch();

    expect(chips()).toEqual([]);
  });
});
