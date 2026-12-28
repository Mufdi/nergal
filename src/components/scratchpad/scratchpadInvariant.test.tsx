// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from "vitest";
import { openNotes } from "@/test/scratchpadWorld";

afterEach(() => void vi.clearAllTimers());

const STEPS = 30;
const tokens = (text: string): string[] => text.match(/<[uo]\d+>/g) ?? [];

// mulberry32: a failing seed replays the same sequence.
function random(seed: number) {
  let state = seed;
  return (below: number) => {
    state = (state + 0x6d2b79f5) | 0;
    let t = Math.imul(state ^ (state >>> 15), 1 | state);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return (((t ^ (t >>> 14)) >>> 0) / 4294967296) * below | 0;
  };
}

async function interleave(seed: number) {
  const next = random(seed);
  const w = await openNotes({ t1: "", t2: "" });
  const log: string[] = [];
  const typed = new Map<string, string>();
  const outside = new Map<string, string>();
  const givenUp = new Set<string>();
  const shownByDisk = new Set<string>();
  w.onText = (_tabId, text) => tokens(text).forEach((token) => shownByDisk.add(token));
  let serial = 0;
  let checkedWrites = 0;

  const fail = (rule: string) => `seed ${seed}: ${rule}\n${log.join("\n")}`;

  function checkWrites() {
    for (const write of w.writes.slice(checkedWrites)) {
      const lost = tokens(write.before ?? "").filter(
        (token) => outside.has(token) && !write.content.includes(token) && !givenUp.has(token),
      );
      expect(lost, fail(`a write to ${write.tabId} replaced outside text`)).toEqual([]);
    }
    checkedWrites = w.writes.length;
  }

  async function choose(label: "Keep mine" | "Load disk version") {
    if (!w.hasButton(label)) return;
    const before = tokens(w.text());
    // Keep mine gives up only what the user was told about: on disk, read by the app, not in the editor.
    if (label === "Keep mine") {
      tokens(w.disk.get(w.activeTab()!) ?? "")
        .filter((token) => outside.has(token) && shownByDisk.has(token) && !before.includes(token))
        .forEach((token) => givenUp.add(token));
    }
    await w.press(label);
    await w.tick();
    if (label === "Load disk version") {
      before.filter((token) => !w.text().includes(token)).forEach((token) => givenUp.add(token));
    }
  }

  const steps: [string, () => Promise<unknown>][] = [
    [
      "type",
      async () => {
        if (!w.hasEditor()) return;
        const token = `<u${(serial += 1)}>`;
        log.push(`  types ${token} in ${w.activeTab()}`);
        typed.set(token, w.activeTab()!);
        await w.type(token);
      },
    ],
    ["wait", () => w.tick([50, 150, 300, 600][next(4)])],
    ["switch tab", () => w.switchTab(w.activeTab() === "t1" ? 2 : 1).catch(() => {})],
    ["close or open the panel", () => (w.hasEditor() ? w.closePanel().then(() => w.tick(200)) : w.openPanel())],
    ["theme", () => w.theme(document.documentElement.dataset.theme === "v1-light" ? "v1-dark" : "v1-light")],
    [
      "outside write",
      async () => {
        const tabId = next(2) ? "t2" : "t1";
        const token = `<o${(serial += 1)}>`;
        const report = next(3) > 0;
        log.push(`  outside adds ${token} to ${tabId}, ${report ? "reported" : "not reported"}`);
        outside.set(token, tabId);
        await w.outside(tabId, `${w.disk.get(tabId) ?? ""}${token}`, { report });
      },
    ],
    [
      "failing save",
      async () => {
        w.failWrites = "disk full";
        await w.tick(400);
        w.failWrites = null;
      },
    ],
    ["keep mine", () => choose("Keep mine")],
    ["load disk", () => choose("Load disk version")],
  ];
  // Typing and waiting carry the interleavings, so they are drawn more often.
  const weighted = [0, 0, 0, 1, 1, 1, 2, 2, 3, 4, 5, 5, 6, 7, 8].map((i) => steps[i]);

  for (let step = 0; step < STEPS; step += 1) {
    const [name, act] = weighted[next(weighted.length)];
    log.push(`${step}: ${name}`);
    await act();
    checkWrites();
  }
  await w.tick(3000);
  if (!w.hasEditor()) await w.openPanel();
  checkWrites();

  for (const [n, tabId] of [
    [1, "t1"],
    [2, "t2"],
  ] as const) {
    if (w.activeTab() !== tabId) await w.switchTab(n);
    await w.tick(1000);
    checkWrites();
    const disk = w.disk.get(tabId) ?? "";
    const held = disk + (w.hasEditor() ? w.text() : "");
    const mine = [...typed].filter(([token, tab]) => tab === tabId && !givenUp.has(token));
    expect(
      mine.map(([token]) => token).filter((token) => !held.includes(token)),
      fail(`typed text of ${tabId} is gone`),
    ).toEqual([]);
    const theirs = [...outside].filter(([token, tab]) => tab === tabId && !givenUp.has(token));
    expect(
      theirs.map(([token]) => token).filter((token) => !disk.includes(token)),
      fail(`outside text of ${tabId} is gone from disk`),
    ).toEqual([]);
  }
}

describe("The invariant of the user", () => {
  it.each([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12])(
    "no interleaving drops or overwrites text without a choice (seed %i)",
    interleave,
    60_000,
  );
});
