// @vitest-environment happy-dom
import { createWorld } from "@/test/translationWorld";
import { backend } from "@/test/translationBackend";
import { fakeToast } from "@/test/fakeToast";
import { describe, expect, it, vi } from "vitest";

vi.mock("@/stores/toast", () => import("@/test/fakeToast"));

describe("Annotate says why it is off during a translation", () => {
  it("says why annotation mode stays off", async () => {
    const world = await createWorld();
    backend.artifacts.set("one/proposal.md", "Proposal one");
    await world.openSpec("one");
    await world.translate();
    await world.answer(0, { "Proposal one": "Propuesta uno" });

    await world.ctrlShiftH();

    expect(fakeToast.live.map((toast) => toast.message)).toContain("Show the original to annotate.");
    expect(world.annotating()).toBe(false);
  });
});
