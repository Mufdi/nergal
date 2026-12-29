import { createStore } from "jotai";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { configAtom, configLoadedAtom } from "@/stores/config";
import {
  prDescriptionMapAtom,
  prGuideErrorMapAtom,
  prGuideMapAtom,
  prViewModeMapAtom,
  readPrDescriptionAtom,
  refusePrDescriptionAtom,
  switchToGuideAtom,
} from "@/stores/prGuide";

const calls = vi.hoisted(() => [] as { cmd: string; args: Record<string, unknown>; resolve: (value: unknown) => void; reject: (error: unknown) => void }[]);

vi.mock("@/lib/tauri", () => ({
  invoke: (cmd: string, args: Record<string, unknown>) =>
    new Promise((resolve, reject) => calls.push({ cmd, args, resolve, reject })),
  listen: async () => () => {},
  generateId: (prefix: string) => `${prefix}-${calls.length}`,
}));

const PR = { workspaceId: "w", prNumber: 1 };
const KEY = "w:1";
function store() {
  const s = createStore();
  s.set(configLoadedAtom, true);
  return s;
}

beforeEach(() => void (calls.length = 0));

describe("switchToGuideAtom", () => {
  it.each([
    ["the setting is off", { pr_guide_auto: false }],
    ["the setting is unknown", { pr_guide_auto: undefined }],
  ])("starts no run when %s", (_case, patch) => {
    const s = store();
    s.set(configAtom, (prev) => ({ ...prev, ...patch }) as typeof prev);

    s.set(switchToGuideAtom, PR);

    expect(s.get(prViewModeMapAtom)[KEY]).toBe("guide");
    expect(calls).toEqual([]);
  });

  it("starts no run before the saved config is known, and none when it arrives", () => {
    const s = createStore();

    s.set(switchToGuideAtom, PR);
    expect(s.get(prViewModeMapAtom)[KEY]).toBe("guide");
    s.set(configLoadedAtom, true);
    expect(calls).toEqual([]);

    s.set(prViewModeMapAtom, {});
    s.set(switchToGuideAtom, PR);
    expect(calls.map((call) => call.cmd)).toEqual(["generate_pr_guide"]);
  });

  it("starts no run when the view already shows", () => {
    const s = store();
    s.set(prViewModeMapAtom, { [KEY]: "guide" });

    s.set(switchToGuideAtom, PR);

    expect(calls).toEqual([]);
  });

  it("keeps a run that the backend cancelled from starting again", async () => {
    const s = store();
    s.set(switchToGuideAtom, PR);
    calls[0].reject({ code: "cancelled" });
    await vi.waitFor(() => expect(s.get(prGuideErrorMapAtom)[KEY]?.code).toBe("cancelled"));
    s.set(prViewModeMapAtom, {});

    s.set(switchToGuideAtom, PR);

    expect(calls).toHaveLength(1);
    expect(s.get(prGuideMapAtom)).toEqual({});
  });
});

describe("The description", () => {
  it("drops an older read that answers late, and keeps each pull request apart", async () => {
    const s = store();
    const older = s.set(readPrDescriptionAtom, { ...PR, updatedAt: "1" });
    const newer = s.set(readPrDescriptionAtom, { ...PR, updatedAt: "2" });
    const other = s.set(readPrDescriptionAtom, { ...PR, prNumber: 2, updatedAt: "1" });
    calls[2].resolve({ body: "other", cut: false });
    calls[1].resolve({ body: "new", cut: false });
    await newer;
    calls[0].resolve({ body: "old", cut: false });
    await Promise.all([older, other]);

    expect(s.get(prDescriptionMapAtom)[KEY].shown?.body).toBe("new");
    expect(s.get(prDescriptionMapAtom)["w:2"].shown?.body).toBe("other");
  });

  it("does not read again by itself after a failure, and keeps a refusal for the same text only", async () => {
    const s = store();
    const read = async (updatedAt: string, body: string | null) => {
      const done = s.set(readPrDescriptionAtom, { ...PR, updatedAt });
      const call = calls[calls.length - 1];
      if (body === null) call.reject("gh failed");
      else call.resolve({ body, cut: false });
      await done;
    };
    await read("1", "deep");
    s.set(refusePrDescriptionAtom, { key: KEY, body: "another text" });
    expect(s.get(prDescriptionMapAtom)[KEY].shown?.refused).toBe(false);
    s.set(refusePrDescriptionAtom, { key: KEY, body: "deep" });

    await read("2", "deep");
    expect(s.get(prDescriptionMapAtom)[KEY].shown?.refused).toBe(true);
    await read("3", null);
    await s.set(readPrDescriptionAtom, { ...PR, updatedAt: "3" });
    expect(calls).toHaveLength(3);
    expect(s.get(prDescriptionMapAtom)[KEY]).toMatchObject({ failedFor: "3", shown: { body: "deep" } });

    await read("4", "short");
    expect(s.get(prDescriptionMapAtom)[KEY].shown?.refused).toBe(false);
  });
});
