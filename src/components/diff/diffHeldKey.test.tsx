// @vitest-environment happy-dom
import { fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { codes, tokenText } from "@/test/diffLookWorld";
import {
  context,
  fileDiff,
  installMetrics,
  numbered,
  painted,
  press,
  renderDiff,
  scrollDiff,
  scroller,
  separators,
} from "@/test/diffWorld";

vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(),
}));

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));

afterEach(() => {
  vi.restoreAllMocks();
});

const chunks = (count: number, lines: (chunk: number) => string[]) =>
  fileDiff(
    "a.ts",
    ...Array.from({ length: count }, (_, i) => ({ oldStart: 1 + i * 100, lines: context(lines(i)) })),
  );
const tenLines = chunks(20, (i) => numbered(10, `chunk ${i}`));
const CHUNK_HEIGHT = 208;

const repeatDown = () => fireEvent.keyDown(document.body, { code: "ArrowDown", repeat: true });

describe("a held chunk key", () => {
  it("waits for the frame and scrolls to the last chunk asked for", async () => {
    installMetrics({ height: 720 });
    renderDiff({ filePath: "a.ts", diff: tenLines });
    await screen.findByText("1/20");

    press("ArrowDown");
    repeatDown();
    repeatDown();

    expect(screen.getByText("4/20")).toBeTruthy();
    expect(scroller()!.scrollTop).toBe(CHUNK_HEIGHT);
    await waitFor(() => expect(scroller()!.scrollTop).toBe(3 * CHUNK_HEIGHT));
    expect(separators().find((el) => el.getAttribute("data-active") === "true")?.textContent).toContain("301");
  });

  it("leaves as much time free as the last mount took", async () => {
    const metrics = installMetrics({ height: 720 });
    const real = performance.now.bind(performance);
    let spent = 0;
    vi.spyOn(performance, "now").mockImplementation(() => real() + spent);
    renderDiff({ filePath: "a.ts", diff: tenLines });
    await screen.findByText("1/20");
    await painted();
    metrics.blockRendered.mockImplementation(() => void (spent += 150));

    press("ArrowDown");
    repeatDown();
    await waitFor(() => expect(scroller()!.scrollTop).toBe(2 * CHUNK_HEIGHT));
    await new Promise((resolve) => setTimeout(resolve, 50));
    repeatDown();
    await new Promise((resolve) => setTimeout(resolve, 50));
    expect(scroller()!.scrollTop, "mounted again before the pause ended").toBe(2 * CHUNK_HEIGHT);
    await waitFor(() => expect(scroller()!.scrollTop).toBe(3 * CHUNK_HEIGHT), { timeout: 3000 });
  });

  it("mounts the last chunk as soon as the key is lifted", async () => {
    installMetrics({ height: 720 });
    renderDiff({ filePath: "a.ts", diff: tenLines });
    await screen.findByText("1/20");

    press("ArrowDown");
    repeatDown();
    repeatDown();
    fireEvent.keyUp(document.body, { code: "ArrowDown" });

    expect(scroller()!.scrollTop).toBe(3 * CHUNK_HEIGHT);
  });

  it("does not delay a key that is pressed again", async () => {
    installMetrics({ height: 720 });
    renderDiff({ filePath: "a.ts", diff: tenLines });
    await screen.findByText("1/20");

    press("ArrowDown");
    repeatDown();
    fireEvent.keyUp(document.body, { code: "ArrowDown" });
    press("ArrowDown");

    expect(scroller()!.scrollTop).toBe(3 * CHUNK_HEIGHT);
    await new Promise((resolve) => setTimeout(resolve, 100));
    expect(scroller()!.scrollTop, "the dropped request must not come back").toBe(3 * CHUNK_HEIGHT);
  });
});

describe("colours ahead of the view", () => {
  it("are there as soon as a chunk out of view is mounted", async () => {
    installMetrics({ height: 100, windowHeight: 100 });
    renderDiff({ filePath: "a.ts", diff: chunks(30, (i) => [`const far${i} = ${i};`]) });
    await painted();
    await waitFor(() => expect(tokenText(codes()[0], "keyword")).toBe("const"));
    await new Promise((resolve) => setTimeout(resolve, 500));

    scrollDiff(100_000);

    const last = codes()[codes().length - 1];
    expect(last.textContent).toBe("const far29 = 29;");
    expect(tokenText(last, "keyword")).toBe("const");
  });
});
