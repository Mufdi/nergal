// @vitest-environment happy-dom
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { refreshViewedAtom, selectViewed, toggleViewedAtom } from "@/stores/viewedFiles";
import { fakeToast, resetFakeToast } from "@/test/fakeToast";
import { digestOf, edit, ROOT, SESSION, sessionStore, settle, viewedBackend } from "@/test/viewedWorld";

vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));

beforeEach(() => {
  resetFakeToast();
});

const A = "src/a.ts";
const B = "src/b.ts";
const ONE = edit(A, "const x = 1;");
const OTHER = edit(B, "const b = 1;");

function world() {
  const backend = viewedBackend();
  backend.write(A, ONE);
  backend.write(B, OTHER);
  const store = sessionStore();
  const check = (...paths: string[]) => store.set(refreshViewedAtom, { sessionId: SESSION, paths });
  const toggle = (path: string, diffText: string) =>
    store.set(toggleViewedAtom, {
      sessionId: SESSION,
      path,
      diffText,
      digest: digestOf(diffText),
    });
  const mark = (path: string) => selectViewed(store.get, SESSION, path)?.marked ?? null;
  const saves = () => backend.calls("set_file_viewed");
  return { backend, store, check, toggle, mark, saves };
}

describe("viewed files store", () => {
  it("An answer changes exactly the paths it asked for and clears those without a mark", async () => {
    const { backend, check, mark } = world();
    backend.mark(A);
    backend.mark(B);
    await check(A, B);
    expect([mark(A), mark(B)]).toEqual([digestOf(ONE), digestOf(OTHER)]);
    expect(invoke).toHaveBeenCalledWith("get_viewed_files", { sessionId: SESSION, paths: [A, B] });

    backend.marks.clear();
    await check(A);

    expect([mark(A), mark(B)]).toEqual([null, digestOf(OTHER)]);
  });

  it("Checks of different paths never cancel each other", async () => {
    const { backend, check, mark } = world();
    backend.mark(A);
    backend.mark(B);
    backend.holding.add("get_viewed_files");
    const first = check(A);
    const second = check(B);

    await backend.held[1].release();
    await backend.held[0].release();
    await Promise.all([first, second]);

    expect([mark(A), mark(B)]).toEqual([digestOf(ONE), digestOf(OTHER)]);
  });

  it("A path with a press that is not saved yet ignores the answer", async () => {
    const { backend, check, toggle, mark } = world();
    await check(A);
    backend.holding.add("set_file_viewed");
    const press = toggle(A, ONE);
    await settle();
    expect(mark(A)).toBe(digestOf(ONE));

    backend.marks.clear();
    await check(A);

    expect(mark(A)).toBe(digestOf(ONE));
    await backend.held[0].release();
    await press;
    expect(mark(A)).toBe(digestOf(ONE));
  });

  it("A path pressed after the check started ignores its answer", async () => {
    const { backend, check, toggle, mark } = world();
    backend.mark(B);
    await check(A, B);
    backend.holding.add("get_viewed_files");
    const stale = check(A, B);
    backend.marks.delete(`${SESSION}|${B}`);

    await toggle(A, ONE);
    await backend.held[0].release();
    await stale;

    expect(mark(A)).toBe(digestOf(ONE));
    expect(mark(B)).toBe(digestOf(OTHER));
  });

  it("A press on one path does not make another path ignore the answer", async () => {
    const { backend, check, toggle, mark } = world();
    await check(A, B);
    backend.mark(B);
    backend.holding.add("get_viewed_files");
    const pending = check(A, B);

    await toggle(A, ONE);
    await backend.held[0].release();
    await pending;

    expect(mark(A)).toBe(digestOf(ONE));
    expect(mark(B)).toBe(digestOf(OTHER));
  });

  it("A press before the first answer is kept and runs with it", async () => {
    const { backend, check, toggle, mark, saves } = world();
    backend.mark(A);
    backend.holding.add("get_viewed_files");
    const first = check(A);
    const press = toggle(A, ONE);
    await settle();
    expect(saves()).toEqual([]);

    await backend.held[0].release();
    await Promise.all([first, press]);
    await settle();

    expect(saves()).toHaveLength(1);
    expect(saves()[0].diffText ?? null).toBeNull();
    expect(mark(A)).toBeNull();
  });

  it("A press after a failed first check saves the text on screen", async () => {
    const { backend, check, toggle, mark, saves } = world();
    backend.holding.add("get_viewed_files");
    const first = Promise.resolve(check(A)).catch(() => {});
    const press = toggle(A, ONE);
    await settle();
    expect(saves()).toEqual([]);

    await backend.held[0].fail("database is locked");
    await Promise.all([first, press]);
    await settle();

    expect(saves()).toEqual([{ sessionId: SESSION, filePath: A, diffText: ONE }]);
    expect(mark(A)).toBe(digestOf(ONE));
  });

  it("An answer that misses one path applies the others and still runs a waiting press", async () => {
    const { backend, check, toggle, mark, saves } = world();
    backend.mark(B);
    const respond = vi.mocked(invoke).getMockImplementation()!;
    vi.mocked(invoke).mockImplementation(async (command, args) => {
      const answer = await respond(command, args);
      if (command !== "get_viewed_files") return answer;
      return (answer as { requested: string }[]).filter((file) => file.requested !== A);
    });

    const first = check(A, B);
    const press = toggle(A, ONE);
    await Promise.all([first, press]);
    await settle();

    expect(mark(B)).toBe(digestOf(OTHER));
    expect(saves()).toEqual([{ sessionId: SESSION, filePath: A, diffText: ONE }]);
    expect(mark(A)).toBe(digestOf(ONE));

    backend.marks.delete(`${SESSION}|${A}`);
    await check(A, B);
    expect(mark(A)).toBe(digestOf(ONE));
  });

  it("A failed save restores the mark and says so", async () => {
    const { backend, check, toggle, mark } = world();
    backend.mark(A);
    await check(A);
    backend.failing.add("set_file_viewed");

    await toggle(A, ONE);
    await settle();

    expect(mark(A)).toBe(digestOf(ONE));
    expect(fakeToast.raised.map((toast) => toast.message)).toEqual([
      "Could not save the viewed mark",
    ]);
  });

  it("The requested spelling and the relative path read one mark", async () => {
    const { backend, check, toggle, mark } = world();
    backend.mark(A);
    await check(`${ROOT}${A}`);
    expect(mark(A)).toBe(digestOf(ONE));
    expect(mark(`${ROOT}${A}`)).toBe(digestOf(ONE));

    await toggle(A, ONE);

    expect(mark(`${ROOT}${A}`)).toBeNull();
  });
});
