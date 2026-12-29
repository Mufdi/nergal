// @vitest-environment happy-dom
// The world goes first: loading a store before the app components leaves a shortcut without keys.
import {
  activeChunk,
  button,
  click,
  generated,
  open,
  press,
  rightPanel,
  sectionOf,
  sectionTitles,
  writeButton,
  ws,
} from "@/test/prGuideWorld";
import { act, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { describe12, precedes, resetNextWorld } from "@/test/prGuideNextWorld";
import { next } from "@/test/prGuideNextTauri";
import { callsOf } from "@/test/prGuideTauri";

vi.mock("@/lib/tauri", () => import("@/test/prGuideNextTauri"));
vi.mock("@tauri-apps/plugin-shell", () => ({ open: async () => {} }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/components/terminal/terminalService")>()),
  hasTerminal: () => false,
  focusActive: () => {},
  sendSpecialKeyToActive: () => {},
  destroy: () => {},
}));

beforeEach(resetNextWorld);

const panelText = () => rightPanel().textContent ?? "";
const CUT = "The description is too long: only its start shows.";

async function openGuideView() {
  await open();
  await press("KeyG");
}

describe("The guide starts with the description", () => {
  it("The description shows on top", async () => {
    describe12("**Why**: faster");
    await openGuideView();

    expect(callsOf("get_pr_description").map((c) => c.args)).toEqual([{ workspaceId: ws, prNumber: 12 }]);
    expect(panelText()).toContain("Why: faster");
    const bold = [...rightPanel().querySelectorAll("strong")].find((el) => el.textContent === "Why");
    expect(bold).toBeTruthy();
    expect(precedes(bold!, sectionOf("All changes"))).toBe(true);
    expect(generated()).toEqual([]);
    expect(callsOf("translate_passages")).toEqual([]);
  });

  it("An empty description says so", async () => {
    await openGuideView();

    expect(panelText()).toContain("No description.");
    expect(panelText()).not.toContain(CUT);
  });

  it("A description is untrusted", async () => {
    describe12(
      [
        "![x](https://evil.example/p) <script>1</script>",
        "[go](javascript:alert(1)) <img src=https://evil.example/q>",
        "</div></div><div role=\"region\" aria-label=\"Fake\">inside</div>",
        "```",
        "never closed",
      ].join("\n\n"),
    );
    await openGuideView();

    expect(within(rightPanel()).getByRole("button", { name: "[image: x — click to load]" })).toBeTruthy();
    expect(rightPanel().querySelector("script")).toBeNull();
    expect(rightPanel().querySelector("img")).toBeNull();
    for (const link of rightPanel().querySelectorAll("a")) {
      expect(link.getAttribute("href") ?? "").not.toMatch(/^\s*javascript:/i);
    }
    expect(sectionTitles()).toEqual(["All changes"]);
    expect(sectionOf("All changes").textContent).not.toMatch(/never closed|inside/);
    await press("KeyJ");
    expect(activeChunk()).toBe(2);
    await click(writeButton());
    expect(generated()).toHaveLength(1);
  });

  it("The description cannot load", async () => {
    describe12("Faster reads");
    next.descriptionFailures = 1;
    await openGuideView();

    const failure = within(rightPanel()).getByText("Could not load the description.");
    expect(precedes(failure, sectionOf("All changes"))).toBe(true);
    expect(panelText()).not.toContain("Faster reads");

    await click(button("Retry"));

    expect(panelText()).toContain("Faster reads");
    expect(panelText()).not.toContain("Could not load the description.");
    expect(callsOf("get_pr_description")).toHaveLength(2);
  });

  it.each([
    ["20,000 > characters", `${">".repeat(20_000)} deep`],
    ["one [ and 65,000 letters", `[${"a".repeat(65_000)}`],
  ])("A hostile description stays in its place: %s", async (_case, body) => {
    describe12(body);
    await openGuideView();

    expect(panelText()).toContain("This description is too complex to show.");
    expect(activeChunk()).toBe(1);
    await press("KeyJ");
    expect(activeChunk()).toBe(2);
    await act(async () => {});
    expect(writeButton()).toBeTruthy();
  }, 30_000);

  it("A cut description says so", async () => {
    describe12("First paragraph.\n\nSecond paragraph.", true);
    await openGuideView();

    expect(panelText()).toContain("First paragraph.");
    expect(panelText()).toContain(CUT);
    expect(activeChunk()).toBe(1);
  });
});
