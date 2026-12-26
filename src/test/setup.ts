import { afterEach, vi } from "vitest";

// Testing Library registers its own cleanup and act() flag only when vitest
// globals are on. The import is dynamic so node tests do not load it.
if (typeof window !== "undefined") {
  const { cleanup } = await import("@testing-library/react");
  (globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
  afterEach(cleanup);
}

// Tests that import UI modules under the node environment hit module-level
// Tauri `listen` calls, which reject without a window; a test that needs the
// real wrapper mocks the module itself and overrides this.
vi.mock("@tauri-apps/api/event", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@tauri-apps/api/event")>();
  return {
    ...actual,
    listen: (...args: Parameters<typeof actual.listen>) =>
      typeof window === "undefined" ? Promise.resolve(() => {}) : actual.listen(...args),
  };
});
