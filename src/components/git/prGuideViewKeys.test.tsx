// @vitest-environment happy-dom
// The world goes first: loading a store before the app components leaves a shortcut without keys.
import {
  CORE,
  SUPPORT,
  activeChunk,
  answer,
  button,
  chunk,
  click,
  diff,
  diffAt,
  file,
  finish,
  fullView,
  generated,
  hints,
  open,
  pickerShown,
  press,
  resetWorld,
  rightPanel,
  section,
  titleButton,
  writeButton,
  writeGuide,
  ws,
} from "@/test/prGuideWorld";
import { act, fireEvent, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { backend } from "@/test/prGuideTauri";

vi.mock("@/lib/tauri", () => import("@/test/prGuideTauri"));
vi.mock("@tauri-apps/plugin-shell", () => ({ open: async () => {} }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/components/terminal/terminalService")>()),
  hasTerminal: () => false,
  focusActive: () => {},
  sendSpecialKeyToActive: () => {},
  destroy: () => {},
}));

beforeEach(resetWorld);

const ctrlRight = () => press("ArrowRight", { ctrlKey: true });
const ctrlLeft = () => press("ArrowLeft", { ctrlKey: true });

async function openFullView() {
  await act(async () => {
    document.dispatchEvent(new CustomEvent("nergal:expand-zen-pr", { detail: { workspaceId: ws } }));
  });
  return fullView();
}

async function closeFullView() {
  // The backdrop is what a user clicks to leave the full view.
  await click(fullView().firstElementChild as HTMLElement);
  expect(screen.queryByRole("dialog", { name: /full view/ })).toBeNull();
}

describe("The guide keys", () => {
  it("The keys cross sections", async () => {
    await open();
    await writeGuide();
    expect(activeChunk()).toBe(3);

    const seen: (number | null)[] = [];
    for (const code of ["KeyJ", "KeyJ", "KeyJ", "KeyK", "KeyK"]) {
      await press(code);
      seen.push(activeChunk());
    }

    expect(seen).toEqual([1, 2, 2, 1, 3]);
    expect(titleButton("Core").getAttribute("aria-expanded")).toBe("true");

    const jumps: (number | null)[] = [];
    for (const jump of [ctrlRight, ctrlRight, ctrlLeft]) {
      await jump();
      jumps.push(activeChunk());
    }
    expect(jumps).toEqual([1, 1, 3]);

    await click(titleButton("Support"));
    expect(activeChunk()).toBe(1);
    expect(titleButton("Support").getAttribute("aria-expanded")).toBe("true");
  });

  it("The hint bar follows the view", async () => {
    await open();
    await writeGuide();
    await press("KeyG");

    expect(diffAt()).not.toBeNull();
    expect(hints()).toMatchObject({ G: "guide", "Ctrl+Left arrow Ctrl+Right arrow": "file" });

    await press("KeyG");

    expect(hints()).toMatchObject({
      "J K": "hunk",
      G: "diff",
      "Ctrl+Left arrow Ctrl+Right arrow": "section",
    });
    expect(hints()).not.toHaveProperty("A");
  });

  it("PR viewer shows its keys", async () => {
    await open();

    expect(hints()).toMatchObject({
      "J K": "hunk",
      A: "annotate",
      G: "guide",
      "Ctrl+Left arrow Ctrl+Right arrow": "file",
      "Ctrl+Shift+K": "picker",
      M: "merge",
    });
  });
});

describe("Between the two views", () => {
  it("G opens the chunk in the Diff view and comes back", async () => {
    await open();
    await ctrlRight();
    expect(diffAt()).toBe("b.ts 1/1");
    await writeGuide();
    await press("KeyJ");
    await press("KeyJ");
    expect(activeChunk()).toBe(2);

    await press("KeyG");
    expect(diffAt()).toBe("a.ts 2/2");

    await press("KeyK");
    expect(diffAt()).toBe("a.ts 1/2");
    await press("KeyG");
    await press("KeyG", { ctrlKey: true });
    await press("KeyG", { shiftKey: true });
    await press("KeyG", { repeat: true });
    expect(diffAt()).toBeNull();
    expect(activeChunk()).toBe(2);

    await click(within(within(rightPanel()).getByRole("group", { name: "Chunk 1" })).getByRole("button", { name: "Open in Diff" }));
    expect(diffAt()).toBe("a.ts 1/2");
  });

  it("A chunk is found in a newer diff", async () => {
    backend.diffs[12] = diff(
      file("a.ts", chunk("fresh", 1), chunk("one", 11), { at: 30, lines: ["-two-old", "+two-edited"] }),
      file("c.ts", chunk("see")),
    );
    await open();
    await writeGuide(answer([section("All", [1, 2, 3])]));

    const landed: (string | null)[] = [];
    for (const n of [1, 2, 3]) {
      // Put the Diff view at c.ts, then come back to guide chunk n.
      await click(button("Diff"));
      for (let i = 0; i < 2 && !diffAt()?.startsWith("c.ts"); i++) await ctrlRight();
      expect(diffAt()).toBe("c.ts 1/1");
      await click(button("Guide"));
      for (let i = 0; i < 3; i++) await press("KeyK");
      for (let i = 1; i < n; i++) await press("KeyJ");
      expect(activeChunk()).toBe(n);
      await press("KeyG");
      landed.push(diffAt());
    }

    expect(landed).toEqual(["a.ts 2/3", "a.ts 1/3", "c.ts 1/1"]);
  });

  const quoted = file('"caf\\303\\251.ts"', chunk("quoted"));
  const plain = file("a.ts", chunk("one"), chunk("two", 20));

  it.each([
    // A quoted file that comes first has no owner; one that comes last is listed under a.ts.
    ["starts with", diff(quoted, plain), 1, [2, 3], 2],
    ["ends with", diff(plain, quoted), 3, [1, 2], 3],
  ])("A quoted file only changes the view: a diff that %s it", async (_case, text, own, others, listed) => {
    backend.diffs[12] = text;
    const user = await open();
        // With a quoted file first the Diff view starts on a nameless file that only the picker can leave.
    await press("KeyK", { ctrlKey: true, shiftKey: true });
    await click(button(/^a\.ts\s*\+/));
    await press("KeyJ");
    expect(diffAt()).toBe(`a.ts 2/${listed}`);
    await writeGuide(answer([section("Quoted", [own]), section("Plain", others)], { diff: text }));
    expect(activeChunk()).toBe(own);

    await click(within(within(rightPanel()).getByRole("group", { name: `Chunk ${own}` })).getByRole("button", { name: "Open in Diff" }));

    expect(diffAt()).toBe(`a.ts 2/${listed}`);
    await press("KeyK");
    expect(diffAt()).toBe(`a.ts 1/${listed}`);
    await press("KeyJ");
    expect(diffAt()).toBe(`a.ts 2/${listed}`);
    await user.keyboard("a");
    expect(screen.getByPlaceholderText(/What should change/)).toBeTruthy();
  });

  it.each(["click", "Enter"])("A file opens in the Diff view: %s", async (how) => {
    await open();
    await writeGuide();
    const view = await openFullView();
    expect(diffAt(view)).toBeNull();
    expect(activeChunk(view)).toBe(3);

    const entry = within(view).getByRole("button", { name: /^a\.ts\s*\+/ });
    if (how === "click") {
      await click(entry);
    } else {
      await act(async () => void fireEvent.mouseDown(within(view).getByText("PR files (2)")));
      await press("Enter");
    }

    expect(diffAt(view)).toContain("a.ts");
  });

  it("The file picker opens in the Diff view", async () => {
    await open();
    await writeGuide();

    await press("KeyK", { ctrlKey: true, shiftKey: true });

    expect(diffAt()).not.toBeNull();
    expect(pickerShown()).toBe(true);

    const view = await openFullView();
    await press("KeyG");
    expect(activeChunk(view)).not.toBeNull();
    await closeFullView();

    expect(pickerShown()).toBe(false);
    expect(activeChunk()).toBe(3);
    await press("KeyJ");
    expect(activeChunk()).toBe(1);
  });

  it("A guide in memory costs nothing", async () => {
    await open({ row: false });
    await click(button(/Guide 12/));
    await press("Escape");
    await press("KeyG");
    await click(writeButton());
    await press("Backspace");
    await click(button(/Guide 15/));
    await finish(answer([CORE, SUPPORT]));
    await press("Backspace");

    await click(button(/Guide 12/));
    expect(pickerShown()).toBe(false);
    expect(activeChunk()).toBe(3);
    await press("KeyJ");
    expect(activeChunk()).toBe(1);

    const view = await openFullView();
    expect(activeChunk(view)).toBe(1);
    await closeFullView();
    expect(activeChunk()).toBe(1);
    await press("Backspace");
    await click(button(/Guide 12/));

    expect(activeChunk()).toBe(1);
    expect(pickerShown()).toBe(false);
    expect(generated()).toHaveLength(1);
  });
});
