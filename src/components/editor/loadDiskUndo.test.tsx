// @vitest-environment happy-dom
import { createPreviewWorld, tick } from "@/test/markdownPreviewHarness";
import { redo, undo } from "@codemirror/commands";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { fake } from "@/test/fakeFileBackend";

beforeEach(() => {
  vi.useFakeTimers();
  fake.reset();
});

afterEach(() => {
  vi.useRealTimers();
});

it("Undo after Load disk version in a file tab", async () => {
  const w = createPreviewWorld();
  await w.open("foo.ts", "one");
  const view = w.view();
  await w.run(() => view.dispatch({ changes: { from: 3, insert: " mine" }, userEvent: "input.type" }));
  fake.disk.set(fake.key(w.sessionId, "foo.ts"), "one theirs");
  await tick(1000);

  await w.press("Load disk version");
  expect(view.state.doc.toString()).toBe("one theirs");

  await w.run(() => void undo(view));
  expect(view.state.doc.toString()).toBe("one mine");
  await w.run(() => void redo(view));
  expect(view.state.doc.toString()).toBe("one theirs");
});
