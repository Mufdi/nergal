// @vitest-environment happy-dom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { pruneSessionStateAction, reopenSessionState } from "@/stores/sessionScope";
import {
  refreshViewedAtom,
  selectViewed,
  toggleViewedAtom,
  viewedFilesMapAtom,
} from "@/stores/viewedFiles";
import { fakeToast, resetFakeToast } from "@/test/fakeToast";
import { digestOf, edit, SESSION, sessionStore, settle, viewedBackend } from "@/test/viewedWorld";

vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));

const A = "src/a.ts";
const ONE = edit(A, "const x = 1;");

function world() {
  const backend = viewedBackend();
  backend.write(A, ONE);
  const store = sessionStore();
  return {
    backend,
    store,
    check: () => store.set(refreshViewedAtom, { sessionId: SESSION, paths: [A] }),
    press: () =>
      store.set(toggleViewedAtom, {
        sessionId: SESSION,
        path: A,
        diffText: ONE,
        digest: digestOf(ONE),
      }),
    mark: () => selectViewed(store.get, SESSION, A)?.marked ?? null,
  };
}

beforeEach(() => {
  resetFakeToast();
  reopenSessionState(SESSION);
});

describe("order of the answers for viewed files", () => {
  it("checks that overlap one in flight wait and run once, with every path", async () => {
    const { backend, store, mark } = world();
    const check = (...paths: string[]) =>
      store.set(refreshViewedAtom, { sessionId: SESSION, paths });
    backend.write("b.ts", ONE);
    backend.holding.add("get_viewed_files");
    const pending = [check(A), check(A), check(A, "b.ts"), check(A, "b.ts")];
    await settle();
    expect(backend.calls("get_viewed_files").map((args) => args.paths)).toEqual([[A], ["b.ts"]]);

    backend.mark(A);
    backend.mark("b.ts");
    await backend.held[0].release();
    await backend.held[1].release();
    await settle();
    expect(backend.held).toHaveLength(3);
    expect(backend.held[2].args.paths).toEqual([A, "b.ts"]);
    await backend.held[2].release();
    await Promise.all(pending);

    expect(mark()).toBe(digestOf(ONE));
    expect(selectViewed(store.get, SESSION, "b.ts")?.marked).toBe(digestOf(ONE));
    expect(backend.calls("get_viewed_files")).toHaveLength(3);
  });

  it("a queued check still runs after the one in flight fails", async () => {
    const { backend, check, mark } = world();
    backend.mark(A);
    backend.holding.add("get_viewed_files");
    const pending = [check(), check()];
    await settle();
    backend.holding.clear();
    await backend.held[0].fail("database is locked");
    await Promise.all(pending);

    expect(mark()).toBe(digestOf(ONE));
    expect(backend.calls("get_viewed_files")).toHaveLength(2);
  });

  it("two quick presses are saved one after the other", async () => {
    const { backend, check, press, mark } = world();
    await check();
    backend.holding.add("set_file_viewed");
    const first = press();
    const second = press();
    await settle();
    expect(backend.held).toHaveLength(1);
    expect(mark()).toBeNull();

    await backend.held[0].release();
    await settle();
    expect(backend.held).toHaveLength(2);
    await backend.held[1].release();
    await Promise.all([first, second]);

    expect(backend.calls("set_file_viewed").map((args) => args.diffText)).toEqual([ONE, null]);
    expect(mark()).toBeNull();
  });

  it("a failed second press returns to the state that was saved", async () => {
    const { backend, check, press, mark } = world();
    await check();
    backend.holding.add("set_file_viewed");
    const first = press();
    const second = press();
    await settle();
    await backend.held[0].release();
    await settle();
    await backend.held[1].fail("database is locked");
    await Promise.all([first, second]);

    expect(mark()).toBe(digestOf(ONE));
    expect(fakeToast.raised).toHaveLength(1);
  });

  it("a session closed during a check gets no entry back and its waiting press is dropped", async () => {
    const { backend, store, check, press } = world();
    backend.holding.add("get_viewed_files");
    const pending = check();
    const waiting = press();
    store.set(pruneSessionStateAction, SESSION);

    await backend.held[0].release();
    await Promise.all([pending, waiting]);

    expect(store.get(viewedFilesMapAtom)[SESSION]).toBeUndefined();
    expect(backend.calls("set_file_viewed")).toEqual([]);
  });
});
