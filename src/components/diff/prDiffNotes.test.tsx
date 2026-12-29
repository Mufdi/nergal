// @vitest-environment happy-dom
import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import {
  contentHeight,
  context,
  fileDiff,
  installMetrics,
  lineTexts,
  numbered,
  painted,
  press,
  scrollDiff,
  scroller,
  type ChunkText,
} from "@/test/diffWorld";
import { chunkCounter, draftField, note, openPr } from "@/test/prDiffWorld";

vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("@tauri-apps/plugin-shell", () => ({ open: async () => {} }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));

afterEach(() => {
  vi.restoreAllMocks();
});

const chunk = (oldStart: number, count: number, name: string): ChunkText => ({
  oldStart,
  lines: context(numbered(count, name)),
});

const shortThenLong = () => fileDiff("a.ts", chunk(1, 10, "short"), chunk(100, 2000, "long"));
const long = () => fileDiff("a.ts", chunk(1, 2000, "line"));

async function openDraft(text: string) {
  press("KeyA");
  const field = await screen.findByPlaceholderText<HTMLTextAreaElement>(/What should change/);
  await waitFor(() => expect(document.activeElement).toBe(field));
  fireEvent.change(field, { target: { value: text } });
  return field;
}

describe("PR annotations", () => {
  it("A draft survives a long scroll", async () => {
    installMetrics({ height: 720 });
    await openPr({ diff: shortThenLong() });
    await painted();
    const field = await openDraft("use a Set");
    field.setSelectionRange(3, 3);
    expect(note(0)?.contains(field)).toBe(true);

    scrollDiff(30_000);

    expect(lineTexts()).not.toContain("short 1");
    expect(draftField()).toBe(field);
    expect(document.activeElement).toBe(field);

    scrollDiff(0);

    expect(lineTexts()).toContain("short 1");
    expect(draftField()).toBe(field);
    expect(field.value).toBe("use a Set");
    expect(document.activeElement).toBe(field);
    expect(field.selectionStart).toBe(3);
    expect(field.selectionEnd).toBe(3);
  });

  it("A saved annotation keeps its place in the height", async () => {
    const metrics = installMetrics({ height: 100 });
    metrics.heights.set("note:0", 80);
    await openPr({ diff: shortThenLong(), annotation: { hunkIndex: 0, text: "use a Set" } });
    await painted();
    expect(note(0)?.textContent).toContain("use a Set");
    expect(contentHeight()).toBe("36316px");

    scrollDiff(30_000);

    expect(note(0)).toBeNull();
    expect(contentHeight()).toBe("36316px");

    press("KeyJ");

    // Centred in a view 100 px high, a separator that starts at 288 puts the view top at 252.
    expect(chunkCounter()).toBe("2/2");
    expect(scroller()!.scrollTop).toBe(252);
    expect(note(0)).toBeNull();
    expect(contentHeight()).toBe("36316px");
  });

  it("Annotating a chunk that scrolled away", async () => {
    installMetrics({ height: 720 });
    await openPr({ diff: long() });
    await painted();
    scrollDiff(30_000);
    expect(lineTexts()).not.toContain("line 1");
    expect(chunkCounter()).toBe("1/1");

    press("KeyA");

    const field = await screen.findByPlaceholderText(/What should change/);
    await waitFor(() => expect(document.activeElement).toBe(field));
    expect(scroller()!.scrollTop).toBe(0);
    expect(note(0)?.contains(field)).toBe(true);
  });

  it("A background refresh keeps the draft", async () => {
    installMetrics({ height: 720 });
    const chunks = [chunk(1, 10, "first"), chunk(100, 10, "second")];
    const viewer = await openPr({ cached: fileDiff("a.ts", ...chunks) });
    await painted();
    const field = await openDraft("keep me");
    expect(note(0)?.contains(field)).toBe(true);
    expect(chunkCounter()).toBe("1/2");

    await viewer.refresh(fileDiff("a.ts", ...chunks, chunk(200, 10, "third")));

    await waitFor(() => expect(chunkCounter()).toBe("1/3"));
    expect(draftField()).toBe(field);
    expect(field.value).toBe("keep me");
    expect(document.activeElement).toBe(field);
  });

  it("A focused annotation control stays mounted", async () => {
    installMetrics({ height: 720 });
    await openPr({ diff: long(), annotation: { hunkIndex: 0, text: "use a Set" } });
    await painted();
    const remove = screen.getByRole("button", { name: "Delete annotation" });
    act(() => remove.focus());
    expect(note(0)?.contains(remove)).toBe(true);

    scrollDiff(30_000);

    expect(lineTexts()).not.toContain("line 1");
    expect(remove.isConnected).toBe(true);
    expect(document.activeElement).toBe(remove);
  });
});
