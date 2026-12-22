import { describe, it, expect, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("sileo", () => ({ sileo: { action: vi.fn(), dismiss: vi.fn(), error: vi.fn(), success: vi.fn(), info: vi.fn() } }));

import commands from "@/lib/ctl/frontend-commands.json";
import { ctlHandlers } from "@/lib/ctl/handlers";

const EXPECTED = [
  "theme.list",
  "theme.set",
  "session.open",
  "session.close",
  "session.tabs",
  "session.activate-new",
  "browser.tab-open",
  "browser.tab-close",
  "layout.get",
  "layout.set",
  "pane.split",
  "pane.close",
  "pane.close-shell",
  "pane.focus",
  "pane.open-shell",
  "panel.open",
  "panel.close",
  "tab.list",
  "tab.open",
  "tab.close",
  "tab.reopen",
  "tab.focus",
  "quake.set",
  "quake.shell-new",
  "quake.shell-focus",
  "quake.shell-close",
  "zen.set",
  "settings.open",
  "settings.close",
  "palette.set",
  "ui.action",
  "ui.workspace-upsert",
  "ui.workspaces-reordered",
  "ui.session-renamed",
  "ui.workspace-delete",
  "ui.session-delete",
  "ui.openspec-retarget",
  "ui.pending-deletes",
  "session.removed",
  "keymap.list",
  "keymap.set",
  "keymap.reset",
  "keymap.reset-all",
  "theme.custom-create",
  "theme.custom-update",
  "theme.custom-delete",
  "notification.history",
  "notification.clear",
  "scratchpad.editors",
];

describe("ctl frontend handlers", () => {
  it("lists every frontend command", () => {
    expect([...commands].sort()).toEqual([...EXPECTED].sort());
  });

  it("has a handler for every name in frontend-commands.json", () => {
    for (const name of commands) {
      expect(typeof ctlHandlers[name], `handler for ${name}`).toBe("function");
    }
  });

  it("has no handler outside frontend-commands.json", () => {
    for (const name of Object.keys(ctlHandlers)) {
      expect(commands, `unnamed handler ${name}`).toContain(name);
    }
  });
});
