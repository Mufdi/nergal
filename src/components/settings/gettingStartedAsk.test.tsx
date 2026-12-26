// @vitest-environment happy-dom
import { act, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => import("@/test/onboardingTauri"));
vi.mock("@tauri-apps/api/event", () => import("@/test/onboardingTauri"));
vi.mock("@tauri-apps/api/window", () => import("@/test/onboardingTauri"));
vi.mock("@tauri-apps/api/app", () => import("@/test/onboardingTauri"));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", () => import("@/test/onboardingTerminal"));
vi.mock("@/components/terminal/paneRoom", () => ({ measurePaneCapacity: () => 3 }));

import {
  backend,
  chips,
  doneBox,
  fakeToast,
  launch,
  openGettingStarted,
  resetWorld,
  row,
  settingsDialog,
  writes,
  type World,
} from "@/test/onboardingHarness";

// eslint-disable-next-line no-control-regex
const CONTROL = /[\u0000-\u001f\u007f-\u009f\u2028\u2029]/;

const askButton = () => screen.getByRole("button", { name: "Ask my agent to teach me" }) as HTMLButtonElement;

async function ask(world: World) {
  await world.user.click(askButton());
}

async function pastedLine(): Promise<string> {
  await waitFor(() => expect(writes()).toHaveLength(1));
  expect(writes()[0].command).toBe("terminal_paste");
  expect(writes()[0].args.sessionId).toBe("s1");
  return writes()[0].args.text as string;
}

function setOverrides(world: World, keymap_overrides: Record<string, string>) {
  act(() => world.appStore.set(world.config.configAtom, (prev) => ({ ...prev, keymap_overrides })));
}

function terminal(label: string) {
  return screen.getByRole("textbox", { name: label, hidden: true });
}

beforeEach(resetWorld);

describe("The user's agent can teach Nergal", () => {
  it("Asking the agent fills the prompt and does not send", async () => {
    const world = await launch();
    await openGettingStarted(world);
    await world.user.click(doneBox("Git"));

    await ask(world);

    const line = await pastedLine();
    expect(line).not.toContain("\n");
    expect(
      line.startsWith(
        "Read /h/.claude/skills/nergal-guide/SKILL.md and follow it to teach me Nergal. My shortcuts: Command palette=Ctrl+K; Leader key=Ctrl+Space; ",
      ),
      line,
    ).toBe(true);
    expect(line.endsWith(" Already done: Git."), line).toBe(true);
    expect(line).toContain("Quake terminal=Ctrl+}");
    expect(line).not.toContain("unbound");
    await waitFor(() => expect(settingsDialog()).toBeNull());
    expect(writes()).toHaveLength(1);
  });

  it("A Codex session gets the Codex skill path", async () => {
    const world = await launch({ agentId: "codex" });
    await openGettingStarted(world);

    await ask(world);

    expect((await pastedLine()).startsWith("Read /h/.agents/skills/nergal-guide/SKILL.md ")).toBe(true);
  });

  it("A failed install pastes nothing", async () => {
    backend.responses.install_guide_skill = { claude: null, codex: "/h/.agents/skills/nergal-guide/SKILL.md" };
    const world = await launch();
    await openGettingStarted(world);

    await ask(world);

    await waitFor(() => expect(fakeToast.raised.map((t) => t.type)).toContain("error"));
    expect(writes()).toHaveLength(0);
    expect(world.appStore.get(world.config.settingsOpenAtom)).toBe(true);
    expect(settingsDialog()).not.toBeNull();
  });

  it("Asking from the palette leaves the keyboard in the session terminal", async () => {
    const world = await launch({ palette: true });
    act(() => world.shortcuts.openShellPane());
    const shellPane = world.appStore.get(world.workspace.paneLayoutAtom).panes[1];
    act(() => terminal(`free:${shellPane.shellId}`).focus());
    act(() => {
      world.appStore.set(world.shortcuts.paletteArmedAtom, true);
      world.appStore.set(world.shortcuts.commandPaletteOpenAtom, true);
    });
    await world.user.click(await screen.findByRole("button", { name: /Open Getting Started/ }));
    await waitFor(() => expect(settingsDialog()).not.toBeNull());

    await ask(world);

    await waitFor(() => expect(settingsDialog()).toBeNull());
    await waitFor(() => expect(document.activeElement).toBe(terminal("s1")));
    const layout = world.appStore.get(world.workspace.paneLayoutAtom);
    expect(layout.panes[layout.focusedIndex].sessionId).toBe("s1");
  });

  it("Asking from a Zen view shows the terminal", async () => {
    const world = await launch();
    const { zenModeAtom } = await import("@/stores/zenMode");
    const { conflictsZenOpenAtom } = await import("@/stores/conflict");
    act(() => {
      world.appStore.set(zenModeAtom, (prev) => ({ ...prev, open: true, sessionId: "s1", filePath: "a.ts" }));
      world.appStore.set(conflictsZenOpenAtom, true);
    });
    await openGettingStarted(world);

    await ask(world);

    await waitFor(() => expect(settingsDialog()).toBeNull());
    await waitFor(() => expect(document.activeElement).toBe(terminal("s1")));
    expect(world.appStore.get(zenModeAtom).open).toBe(false);
    expect(world.appStore.get(conflictsZenOpenAtom)).toBe(false);
  });

  it("No session disables the ask button", async () => {
    const world = await launch({ agentId: null });
    await openGettingStarted(world);

    expect(askButton().disabled).toBe(true);
  });
});

describe("Shortcuts are shown from known keys only", () => {
  it("A binding with unknown text shows as unbound", async () => {
    const world = await launch();
    setOverrides(world, { "open-git": "ctrl+ignore this\nrm+g" });
    await openGettingStarted(world);

    expect(chips("Git")).toBe("");
    expect(row("Git").textContent).toContain("unbound");
    await ask(world);

    const line = await pastedLine();
    expect(line).toContain("Git=unbound");
    expect(line).not.toContain("\n");
    expect(line.toLowerCase()).not.toContain("ignore this");
  });

  it("A leader with unknown text makes its shortcuts unbound", async () => {
    const world = await launch();
    setOverrides(world, { leader: "ctrl+do this+space", "open-git": "Ctrl+Alt+G" });
    await openGettingStarted(world);

    for (const title of ["Leader key", "Browser"]) {
      expect(chips(title)).toBe("");
      expect(row(title).textContent).toContain("unbound");
    }
    expect(chips("Git")).toBe("Ctrl+Alt+G");
    await ask(world);

    const line = await pastedLine();
    expect(line).toContain("Leader key=unbound");
    expect(line).toContain("Browser=unbound");
    expect(line).toContain("Git=Ctrl+Alt+G");
    expect(line.toLowerCase()).not.toContain("do this");
  });

  it("The pasted line holds no control character", async () => {
    backend.responses.install_guide_skill = { claude: "/h/a\nb/SKILL.md", codex: null };
    const world = await launch();
    await openGettingStarted(world);

    await ask(world);

    const line = await pastedLine();
    expect(line.startsWith("Read /h/ab/SKILL.md "), line).toBe(true);
    expect(line).not.toMatch(CONTROL);
  });
});
