// @vitest-environment happy-dom
import { screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { added, fileDiff, installMetrics, numbered, painted, renderDiff } from "@/test/diffWorld";

vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(),
}));

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));

afterEach(() => {
  vi.restoreAllMocks();
});

const HEADER_PATH = "src/lib/a.ts";

async function showHeader(adds: number, removes: number) {
  const lines = [...numbered(removes, "gone").map((line) => `-${line}`), ...added(numbered(adds, "new"))];
  const view = renderDiff({ filePath: HEADER_PATH, diff: fileDiff(HEADER_PATH, { oldStart: 1, lines }) });
  await painted();
  return view;
}

function barSegments() {
  const bar = document.querySelector("[data-diff-bar]");
  expect(bar, "[data-diff-bar]").not.toBeNull();
  const kinds = [...bar!.children].map((segment) => segment.getAttribute("data-segment"));
  return {
    total: kinds.length,
    add: kinds.filter((kind) => kind === "add").length,
    remove: kinds.filter((kind) => kind === "remove").length,
  };
}

describe("diff header", () => {
  it("Header proportion", async () => {
    installMetrics();
    const first = await showHeader(62, 14);

    const folder = document.querySelector("[data-diff-folder]");
    expect(folder, "[data-diff-folder]").not.toBeNull();
    expect(folder!.textContent).toBe("src/lib/");
    expect(folder!.parentElement!.textContent).toContain(HEADER_PATH);
    expect(screen.getByText("+62")).toBeTruthy();
    expect(screen.getByText("-14")).toBeTruthy();
    expect(barSegments()).toEqual({ total: 5, add: 4, remove: 1 });
    first.unmount();

    await showHeader(99, 1);

    expect(screen.getByText("+99")).toBeTruthy();
    expect(barSegments()).toEqual({ total: 5, add: 4, remove: 1 });
  });
});
