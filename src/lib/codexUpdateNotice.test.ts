// @vitest-environment happy-dom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { sileo, Toaster } from "sileo";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@/lib/tauri", () => ({
  invoke,
  listen: () => Promise.resolve(() => {}),
}));

import { announceCodexUpdate } from "@/lib/codexUpdateNotice";
import { appStore } from "@/stores/jotaiStore";
import { toastsAtom, type Toast } from "@/stores/toast";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const emit = (toast: Toast) => appStore.set(toastsAtom, toast);

const nergalUpdate: Toast = {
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
          literalTitle: true,
        },
      ],
    ]);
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
  let host: HTMLElement;
  let root: Root;

  const visibleTitles = () =>
    Array.from(host.ownerDocument.querySelectorAll("[data-sileo-toast]"))
      .filter((toast) => toast.getAttribute("data-exiting") !== "true")
      .map((toast) => toast.querySelector('[data-layer="current"] [data-sileo-title]')?.textContent)
      .sort();

  beforeEach(async () => {
    invoke.mockResolvedValue("0.180.0");
    host = document.body.appendChild(document.createElement("div"));
    root = createRoot(host);
    await act(async () => root.render(createElement(Toaster)));
  });

  afterEach(async () => {
    await act(async () => {
      sileo.clear();
      root.unmount();
    });
    host.remove();
  });

  it.each([
    ["Nergal answers first", true],
    ["Codex answers first", false],
  ])("when %s", async (_name, nergalFirst) => {
    await act(async () => {
      if (nergalFirst) emit(nergalUpdate);
      await announceCodexUpdate(emit);
      if (!nergalFirst) emit(nergalUpdate);
    });

    expect(visibleTitles()).toEqual(["Codex update available", "Update available"]);
  });
});
