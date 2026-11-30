import { describe, expect, it, vi } from "vitest";
import { disposeResources, hideResources } from "./entryLifecycle";
import { createGifPlayer } from "./gifPlayer";
import { createImageCache } from "./imageCache";

const HASH = "a".repeat(64);

async function flush() {
  for (let i = 0; i < 20; i++) await Promise.resolve();
}

function animBuf(): ArrayBuffer {
  const out = new ArrayBuffer(9 + 4 + 2 * 4 + 2 * 4);
  const view = new DataView(out);
  view.setUint8(0, 2);
  view.setUint32(1, 1, true);
  view.setUint32(5, 1, true);
  view.setUint32(9, 2, true);
  return out;
}

async function playingEntry() {
  let nextId = 1;
  let now = 0;
  const timers = new Map<number, { at: number; fn: () => void }>();
  const bitmap = { width: 1, height: 1, close: vi.fn<() => void>() };
  const animations = createGifPlayer({
    now: () => now,
    setTimeout: (fn, ms) => {
      const id = nextId++;
      timers.set(id, { at: now + ms, fn });
      return id;
    },
    clearTimeout: (id) => {
      timers.delete(id);
    },
    shouldRun: () => true,
    onFrame: () => {},
  });
  const images = createImageCache({
    key: "sess::shell",
    fetch: () => Promise.resolve(animBuf()),
    decode: () => Promise.resolve(bitmap),
    onReady: () => {},
    onDrop: (hash) => animations.forget(hash),
  });
  images.get(HASH);
  await flush();
  animations.start(HASH, [100, 200]);
  const [id, first] = [...timers.entries()][0];
  now = first.at;
  timers.delete(id);
  first.fn();
  return { images, animations, timers, bitmap };
}

describe("entryLifecycle", () => {
  it.each([
    ["hideResources", hideResources],
    ["disposeResources", disposeResources],
  ])("%s clears every timer, empties the cache and forgets the frame position", async (_name, release) => {
    const entry = await playingEntry();
    expect(entry.animations.frameOf(HASH)).toBe(1);
    expect(entry.timers.size).toBe(1);

    release(entry);

    expect(entry.timers.size).toBe(0);
    expect(entry.images.bytes()).toBe(0);
    expect(entry.animations.frameOf(HASH)).toBe(0);
  });
});
