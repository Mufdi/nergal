// @vitest-environment happy-dom
// The world goes first: loading a store before the app components leaves a shortcut without keys.
import { answer, diff, file, guideChunk, open, resetWorld, section, writeGuide } from "@/test/prGuideWorld";
import { waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { codes, markedText, tokenText } from "@/test/diffLookWorld";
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

const LINES = ["const total = 1;", "const total = 2;"];

describe("The Guide view rows", () => {
  it("Guide rows", async () => {
    const changed = diff(file("a.ts", { lines: [`-${LINES[0]}`, `+${LINES[1]}`] }));
    backend.diffs[12] = changed;
    await open();
    await writeGuide(answer([section("Core", [1])], { diff: changed }));

    const chunk = guideChunk(1)!;
    expect(chunk.querySelectorAll('[data-diff-row="line"]')).toHaveLength(2);
    expect(codes(chunk).map((code) => code.textContent)).toEqual(LINES);
    expect(codes(chunk).map((code) => code.previousElementSibling?.textContent)).toEqual(["-", "+"]);
    expect(chunk.querySelector('[data-old="1"]')).not.toBeNull();
    expect(chunk.querySelector('[data-new="1"]')).not.toBeNull();

    await waitFor(() => {
      expect(codes(chunk).map((code) => tokenText(code, "keyword"))).toEqual(["const", "const"]);
      expect(codes(chunk).map(markedText)).toEqual(["1", "2"]);
    });
    expect(codes(chunk).map((code) => code.textContent)).toEqual(LINES);
  });
});
