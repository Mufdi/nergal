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
  it("an older check that lands last does not replace the newer answer", async () => {
    const { backend, check, mark } = world();
    backend.holding.add("get_viewed_files");
    const older = check();
    backend.mark(A);
    const newer = check();

    await backend.held[1].release();
    await backend.held[0].release();
    await Promise.all([older, newer]);

    expect(mark()).toBe(digestOf(ONE));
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
