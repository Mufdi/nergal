// @vitest-environment happy-dom
import { beforeEach, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: (cmd: string, args?: { sessionId?: string }) =>
    Promise.resolve(cmd === "list_aux_shells" && args?.sessionId === "free" ? ["free::x1"] : undefined),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", () => ({
  focusActive: vi.fn(),
  dropShellEntry: vi.fn(),
  destroy: vi.fn(),
}));
vi.mock("@/components/terminal/paneRoom", () => ({ measurePaneCapacity: () => 1 }));

import { closeToast, fakeToast, resetFakeToast } from "@/test/fakeToast";
import { configLoadedAtom } from "./config";
import { appStore } from "./jotaiStore";
import { notificationHistoryAtom } from "./notifications";
import { reattachFreeShells, resetShellReattachForTests, unplacedShellIdsAtom } from "./shellReattach";
import { workspacesAtom } from "./workspace";

beforeEach(async () => {
  resetFakeToast();
  resetShellReattachForTests();
  document.body.innerHTML = "<div data-pane-row></div>";
  (window as unknown as { happyDOM: { setURL: (url: string) => void } }).happyDOM.setURL(
    "http://localhost/?nergal-reload=crash",
  );
  appStore.set(configLoadedAtom, true);
  appStore.set(workspacesAtom, []);
  appStore.set(notificationHistoryAtom, []);
  await reattachFreeShells();
  expect(appStore.get(unplacedShellIdsAtom)).toEqual(["x1"]);
});

it("The notice follows the waiting shells", () => {
  expect(fakeToast.live[0].description).toMatch(/^1 shell is still running/);

  appStore.set(unplacedShellIdsAtom, []);

  expect(fakeToast.live).toHaveLength(1);
  expect(fakeToast.live[0].description).toBeUndefined();
  expect(appStore.get(notificationHistoryAtom)).toHaveLength(1);
});

it("a closed notice does not come back", () => {
  closeToast("ui-reloaded");

  appStore.set(unplacedShellIdsAtom, []);

  expect(fakeToast.live).toEqual([]);
});
