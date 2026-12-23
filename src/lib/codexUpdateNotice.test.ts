// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@/lib/tauri", () => ({
  invoke,
  listen: () => Promise.resolve(() => {}),
}));

import { announceCodexUpdate } from "@/lib/codexUpdateNotice";
import type { Toast } from "@/stores/toast";
import { loadToastApp, settle, titles, unmountToasts, type ToastInput } from "@/test/toastHarness";

const nergalUpdate: ToastInput = {
  message: "Update available",
  description: "Nergal v9.9.9 is out.",
  type: "info",
  action: { label: "Open About", onClick: () => {} },
};

beforeEach(() => {
  invoke.mockReset();
});

describe("announceCodexUpdate", () => {
  it("A newer Codex release shows a toast", async () => {
    invoke.mockResolvedValue("0.180.0");
    const notify = vi.fn<(toast: Toast) => void>();

    await announceCodexUpdate(notify);

    expect(invoke.mock.calls.map((call) => call[0])).toEqual(["check_codex_update"]);
    expect(notify.mock.calls).toEqual([
      [
        {
          id: "codex-update",
          type: "info",
          message: "Codex update available",
          description: 'Codex v0.180.0 is out. Run "codex update" in a terminal.',
        },
      ],
    ]);
    expect(Object.keys(notify.mock.calls[0][0])).not.toContain("literalTitle");
  });

  it.each([
    ["no newer release", () => Promise.resolve(null)],
    ["a failed command", () => Promise.reject(new Error("offline"))],
  ])("shows nothing for %s", async (_name, answer) => {
    invoke.mockImplementation(answer);
    const notify = vi.fn<(toast: Toast) => void>();

    await expect(announceCodexUpdate(notify)).resolves.toBeUndefined();

    expect(notify).not.toHaveBeenCalled();
  });
});

describe("Both update toasts stay visible", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    invoke.mockResolvedValue("0.180.0");
  });

  afterEach(async () => {
    await unmountToasts();
    vi.useRealTimers();
  });

  it.each([
    ["Nergal answers first", true],
    ["Codex answers first", false],
  ])("when %s", async (_name, nergalFirst) => {
    const app = await loadToastApp();
    await app.show();
    const raised: Promise<string>[] = [];

    if (nergalFirst) await app.raise(nergalUpdate);
    await announceCodexUpdate((toast) => raised.push(app.raise(toast)));
    await Promise.all(raised);
    if (!nergalFirst) await app.raise(nergalUpdate);
    await settle();

    expect([...titles()].sort()).toEqual(["Codex update available", "Update available"]);
  });
});
