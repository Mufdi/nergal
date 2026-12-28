// @vitest-environment happy-dom
import { screen, waitFor, within } from "@testing-library/react";
import { createStore } from "jotai";
import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { DiffView } from "@/components/plan/DiffView";
import { ZenMode } from "@/components/zen/ZenMode";
import { openZenModeAtom } from "@/stores/zenMode";
import {
  answerDiffs,
  context,
  fileDiff,
  installMetrics,
  lineTexts,
  numbered,
  painted,
  PATH,
  press,
  renderDiff,
  renderInStore,
  rows,
  scrollDiff,
  scroller,
  separators,
  SESSION,
  tenLineChunks,
} from "@/test/diffWorld";

vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(),
}));

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));

afterEach(() => {
  vi.restoreAllMocks();
});

const FILES = [PATH, "src/b.ts"];

function PanelDiff() {
  const [filePath, setFilePath] = useState(FILES[0]);
  return (
    <div data-testid="panel">
      <DiffView
        filePath={filePath}
        sessionId={SESSION}
        onNavFile={() => setFilePath((current) => FILES[1 - FILES.indexOf(current)])}
      />
    </div>
  );
}

const threeChunks = (path: string) =>
  fileDiff(
    path,
    ...[1, 101, 201].map((oldStart) => ({
      oldStart,
      lines: [`-${path} ${oldStart} old`, `+${path} ${oldStart} new`],
    })),
  );

describe("chunk keys and collapse", () => {
  it("Keys move between chunks", async () => {
    installMetrics({ height: 720 });
    renderDiff({ diff: fileDiff(PATH, ...tenLineChunks(20)) });
    await screen.findByText("1/20");

    for (const [code, counter] of [
      ["KeyJ", "2/20"],
      ["KeyJ", "3/20"],
      ["KeyK", "2/20"],
      ["ArrowDown", "3/20"],
    ]) {
      press(code);
      expect(screen.getByText(counter)).toBeTruthy();
    }

    expect(scroller()?.scrollTop, "scrollTop of [data-diff-scroller]").toBe(416);
  });

  it("Only the full view answers while it is open", async () => {
    installMetrics();
    answerDiffs(threeChunks);
    const store = createStore();
    store.set(openZenModeAtom, { filePath: FILES[0], sessionId: SESSION, files: FILES });
    renderInStore(
      <>
        <PanelDiff />
        <ZenMode />
      </>,
      store,
    );
    const panel = screen.getByTestId("panel");
    const full = screen.getByRole("dialog", { name: "Git full diff review" });
    await within(panel).findByText("1/3");
    await within(full).findByText("1/3");

    press("KeyJ");
    expect(within(full).getByText("2/3")).toBeTruthy();
    expect(within(panel).getByText("1/3")).toBeTruthy();

    press("ArrowRight", { ctrlKey: true });
    await waitFor(() => expect(full.textContent).toContain("src/b.ts 1 new"));
    expect(panel.textContent).toContain("src/a.ts 1 new");
    expect(panel.textContent).not.toContain("src/b.ts 1 new");
  });

  it("Collapse from the middle of a huge chunk", async () => {
    installMetrics({ height: 720 });
    renderDiff({
      diff: fileDiff(
        PATH,
        { oldStart: 1, lines: context(numbered(20_000)) },
        { oldStart: 30_001, lines: context(numbered(5, "tail")) },
      ),
    });
    await screen.findByText("1/2");
    scrollDiff(180_000);

    press("Space");
    expect(scroller()!.scrollTop).toBe(0);
    expect(separators()[0].textContent).toContain("20000 lines hidden");
    expect(lineTexts()).toEqual(numbered(5, "tail"));

    press("Space");
    expect(separators()[0].textContent).not.toContain("lines hidden");
    expect(lineTexts()).toContain("line 1");
    expect(rows().length).toBeLessThanOrEqual(160);
  });

  it("A chunk key renders no other block again", async () => {
    const metrics = installMetrics({ height: 720 });
    renderDiff({ diff: fileDiff(PATH, ...tenLineChunks(20)) });
    await painted();
    const others = [201, 301, 401].map((oldStart) => `${PATH}:${oldStart}:`);
    const renders = (prefix: string) =>
      metrics.blockRendered.mock.calls.filter(([key]) => key.startsWith(prefix)).length;
    for (const prefix of others) expect(renders(prefix), prefix).toBeGreaterThan(0);
    metrics.blockRendered.mockClear();

    press("KeyJ");

    expect(separators()[1].getAttribute("data-active")).toBe("true");
    expect(scroller()!.scrollTop).toBe(208);
    expect(others.map(renders)).toEqual([0, 0, 0]);
  });
});
