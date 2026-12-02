import { beforeEach, describe, expect, it, vi } from "vitest";

const sileoMock = vi.hoisted(() => ({
  action: vi.fn(() => "toast-id"),
  dismiss: vi.fn(),
  error: vi.fn(),
  success: vi.fn(),
  info: vi.fn(),
}));
vi.mock("@/lib/tauri", () => ({ invoke: vi.fn() }));
vi.mock("sileo", () => ({ sileo: sileoMock }));
vi.mock("@/lib/paneLayout", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/lib/paneLayout")>()),
  MIN_PANE_COLS: 72,
}));

import { appStore } from "./jotaiStore";
import { openInNewPaneAction } from "./panes";
import { paneLayoutAtom } from "./workspace";

beforeEach(() => {
  sileoMock.info.mockClear();
  appStore.set(paneLayoutAtom, {
    panes: [
      { id: "pane-0", sessionId: "s1", size: 50 },
      { id: "pane-1", sessionId: "s2", size: 50 },
    ],
    focusedIndex: 0,
    nextPaneId: 2,
  });
});

describe("no-room toast", () => {
  it("states the minimum from MIN_PANE_COLS", () => {
    appStore.set(openInNewPaneAction, { sessionId: "s3", capacity: 2 });
    expect(sileoMock.info).toHaveBeenCalledWith(
      expect.objectContaining({ description: expect.stringContaining("72 columns") }),
    );
  });
});
