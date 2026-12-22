// @vitest-environment happy-dom
import { launch, type World } from "@/test/autosaveMocks";
import { fake, type Gate } from "@/test/fakeFileBackend";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

// The gutters and highlighters of the stock setup triple the cost of each view in happy-dom.
vi.mock("codemirror", () => ({ basicSetup: [] }));

const SEEDS = 70;
const STEPS = 10;

let w: World;

beforeEach(async () => {
  fake.reset();
  w = await launch();
});

afterEach(async () => {
  await w.dispose();
});

// mulberry32
function prng(seed: number): () => number {
  let a = seed;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 14), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

async function ordering(seed: number): Promise<string | null> {
  const random = prng(seed);
  const path = `r${seed}.txt`;
  const key = fake.key("s1", path);
  const held: Gate[] = [];
  const typed: string[] = [];
  const foreign: string[] = [];
  const firstWrite = fake.writes.length;
  let shown = true;
  await w.open("s1", path, "start");

  const editable = () => shown && w.hasEditor();
  const ops = [
    async () => {
      if (!editable()) return;
      typed.push(`<u${typed.length}>`);
      await w.type(typed[typed.length - 1]);
    },
    async () => w.ctrlS(),
    async () => {
      shown = false;
      await w.hide();
    },
    async () => {
      shown = true;
      await w.show("s1", path);
    },
    async () => w.tick(Math.floor(random() * 1500)),
    async () => {
      foreign.push(`<agent${foreign.length}>`);
      w.writeDisk("s1", path, foreign[foreign.length - 1]);
    },
    async () => w.note(path),
    async () => void held.push(fake.hold("save_file_if_unchanged", path)),
    async () => void held.push(fake.hold("read_file_content", path)),
    async () => {
      held.shift()?.release();
      await w.tick();
    },
  ];
  // Edits are weighted up so that most orderings have text at risk.
  const weighted = [...ops, ops[0], ops[0], ops[4]];
  for (let step = 0; step < STEPS; step += 1) await weighted[Math.floor(random() * weighted.length)]();

  fake.releaseAll();
  await w.show("s1", path);
  for (let i = 0; i < 3; i += 1) await w.tick(1100);
  // An agent write with no report reaches a clean tab only when it shows again.
  await w.hide();
  await w.show("s1", path);

  const writes = fake.writes.slice(firstWrite).filter((write) => write.key === key);
  for (const write of writes) {
    if (write.before !== null && foreign.includes(write.before) && !write.content.includes(write.before)) {
      return `a save replaced ${write.before}, which the tab never held, with ${write.content}`;
    }
  }
  if (fake.maxSaving > 1) return "two saves of one tab ran at the same time";
  const text = w.text();
  const lost = typed.filter((token) => !text.includes(token) && !writes.some((write) => write.content.includes(token)));
  if (lost.length > 0) return `typed text ${lost.join("")} is neither on disk nor in the tab`;
  const dirty = w.dirty("s1", path);
  const notice = /Not saved: |Autosave is paused/.test(w.screen());
  if (!dirty && text !== w.disk("s1", path)) return `the tab is clean with "${text}" but disk holds "${w.disk("s1", path)}"`;
  if (dirty && !notice) return "the tab is still unsaved without a notice";
  await w.agentDiscard(path);
  return null;
}

describe("Autosave under random orderings", () => {
  it(
    "keeps foreign versions and typed text across edits, saves, hides, refreshes and agent writes",
    async () => {
      for (let seed = 1; seed <= SEEDS; seed += 1) {
        const broken = await ordering(seed);
        expect(broken, `seed ${seed}`).toBeNull();
      }
    },
    20_000,
  );
});
