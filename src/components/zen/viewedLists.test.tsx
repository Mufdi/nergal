// @vitest-environment happy-dom
import { render } from "@testing-library/react";
import { Provider } from "jotai";
import type { ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { FilesChip } from "@/components/git/chips/FilesChip";
import { DiffView } from "@/components/plan/DiffView";
import { ZenMode } from "@/components/zen/ZenMode";
import { openZenModeAtom } from "@/stores/zenMode";
import { installMetrics } from "@/test/diffWorld";
import {
  edit,
  expectPressed,
  filesRow,
  markIn,
  nextCheck,
  pressV,
  SESSION,
  sessionStore,
  settle,
  viewedBackend,
  zenRow,
  zenTitle,
} from "@/test/viewedWorld";

vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("@tauri-apps/plugin-shell", () => ({ open: async () => {} }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
  installMetrics();
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

const FILES = ["a.ts", "b.ts", "c.ts"];

/// a.ts is viewed, b.ts changed since viewed, c.ts has no mark.
function threeFiles() {
  const backend = viewedBackend();
  for (const path of FILES) backend.write(path, edit(path, `const ${path[0]} = 2;`));
  backend.mark("a.ts");
  backend.mark("b.ts", edit("b.ts", "const b = 1;"));
  backend.changes({ unstaged: FILES });
  return backend;
}

async function show(ui: ReactNode, store = sessionStore()) {
  const view = render(<Provider store={store}>{ui}</Provider>);
  await settle();
  return { store, ...view };
}

async function showFull(filePath: string, files: string[]) {
  const store = sessionStore();
  store.set(openZenModeAtom, { filePath, sessionId: SESSION, files });
  return show(<ZenMode />, store);
}

describe("The file lists show the marks", () => {
  it("The Files list shows both states", async () => {
    threeFiles();
    await show(<FilesChip sessionId={SESSION} ahead={0} />);
    await nextCheck();

    expect(markIn(filesRow("a.ts"))).toBe("Viewed");
    expect(markIn(filesRow("b.ts"))).toBe("Changed since viewed");
    expect(markIn(filesRow("c.ts"))).toBeNull();
  });

  it("The full view counts the viewed files", async () => {
    threeFiles();
    await showFull("c.ts", FILES);

    expect(markIn(zenRow(3, "a.ts"))).toBe("Viewed");
    expect(markIn(zenRow(3, "b.ts"))).toBe("Changed since viewed");
    expect(markIn(zenRow(3, "c.ts"))).toBeNull();
    expect(zenTitle(3).textContent).toContain("Files (3)");
    expect(zenTitle(3).textContent).toContain("1 viewed");

    await pressV();

    expect(zenTitle(3).textContent).toContain("2 viewed");
    expect(markIn(zenRow(3, "c.ts"))).toBe("Viewed");
  });

  it("The full view loads its own marks", async () => {
    const backend = threeFiles();
    backend.mark("b.ts");

    await showFull("c.ts", FILES);

    expect(markIn(zenRow(3, "a.ts"))).toBe("Viewed");
    expect(markIn(zenRow(3, "b.ts"))).toBe("Viewed");
    expect(backend.calls("get_git_status")).toEqual([]);
  });

  it("The marks do not wait for the timer", async () => {
    const backend = threeFiles();
    backend.mark("b.ts");
    backend.holding.add("get_git_status");
    const list = await show(<FilesChip sessionId={SESSION} ahead={0} />);
    backend.holding.clear();

    await backend.held[0].release();
    await settle();

    expect(markIn(filesRow("a.ts"))).toBe("Viewed");
    expect(markIn(filesRow("b.ts"))).toBe("Viewed");
    list.unmount();

    const tab = await show(<DiffView filePath="c.ts" sessionId={SESSION} />);
    expectPressed(false);
    tab.rerender(
      <Provider store={tab.store}>
        <DiffView filePath="b.ts" sessionId={SESSION} />
      </Provider>,
    );
    await settle();
    expectPressed(true);
  });

  it("No marks, no reads", async () => {
    const backend = viewedBackend();
    const files = Array.from({ length: 40 }, (_, i) => `f${i}.ts`);
    for (const path of files) backend.write(path, edit(path, "const x = 1;"));
    backend.changes({ unstaged: files });

    await show(<FilesChip sessionId={SESSION} ahead={0} />);
    await nextCheck();

    const asked = backend.calls("get_viewed_files");
    expect(asked.length).toBeGreaterThan(0);
    expect(asked.slice(-1)[0]).toEqual({ sessionId: SESSION, paths: files });
    expect(backend.calls("get_file_diff")).toEqual([]);
  });
});
