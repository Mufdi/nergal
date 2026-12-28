// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from "vitest";
import { fake } from "@/test/fakeFileBackend";
import { inConflict, openNotes, type ScratchpadWorld } from "@/test/scratchpadWorld";

afterEach(() => void vi.clearAllTimers());

/// The first list asked from now on answers last, with what the folder held when it was asked.
function answerTheFirstListLate() {
  const list = fake.handlers.get("scratchpad_list_tabs")!;
  let asked = 0;
  fake.handlers.set("scratchpad_list_tabs", async (args) => {
    const late = asked === 0;
    asked += 1;
    const result = await list(args);
    if (late) await new Promise((resolve) => setTimeout(resolve, 40));
    return result;
  });
}

// React renders only when an `act` ends, so one long tick would hold every effect back.
async function settle(w: ScratchpadWorld) {
  for (let ms = 0; ms < 100; ms += 1) await w.tick(1);
}

describe("An old list never adds a second note", () => {
  it.each(["Discard note", "Close without saving"])("after %s on the only note", async (button) => {
    const w = button === "Discard note" ? await openNotes() : await inConflict();
    if (button === "Discard note") {
      await w.type(" mine");
      await w.outsideDelete("t1");
    } else {
      await w.closeTab(1);
    }
    await w.tick(1000);
    expect(w.hasButton(button)).toBe(true);
    answerTheFirstListLate();

    await w.press(button);
    await settle(w);

    expect(w.called("scratchpad_create_tab")).toBe(1);
    expect([...w.disk.values()]).toEqual([""]);
    expect(w.tabIds()).toEqual([...w.disk.keys()]);
    expect(w.activeTab()).toBe(w.tabIds()[0]);
  });
});
