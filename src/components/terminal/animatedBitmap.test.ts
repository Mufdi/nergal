import { describe, expect, it, vi } from "vitest";
import { decodeAnimated } from "./animatedBitmap";
import { parseImageHeader } from "./imageCache";

function animatedHeader(frames: number[][], delays: number[], width = 1, height = 1) {
  const frameBytes = width * height * 4;
  const buf = new ArrayBuffer(9 + 4 + frames.length * frameBytes + delays.length * 4);
  const view = new DataView(buf);
  view.setUint8(0, 2);
  view.setUint32(1, width, true);
  view.setUint32(5, height, true);
  view.setUint32(9, frames.length, true);
  frames.forEach((px, i) => new Uint8Array(buf, 13 + i * frameBytes, frameBytes).set(px));
  delays.forEach((ms, i) => view.setUint32(13 + frames.length * frameBytes + i * 4, ms, true));
  return parseImageHeader(buf);
}

function deferred<T>() {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((res) => {
    resolve = res;
  });
  return { promise, resolve };
}

const bitmap = () => ({ width: 1, height: 1, close: vi.fn<() => void>() });

describe("decodeAnimated", () => {
  it("decodes every frame, reads the unaligned delays and closes all frames on close", async () => {
    const header = animatedHeader([[1, 2, 3, 4], [5, 6, 7, 8]], [100, 250]);
    const made = [bitmap(), bitmap()];
    const seen: number[][] = [];
    const createBitmap = vi.fn((pixels: Uint8ClampedArray<ArrayBuffer>) => {
      seen.push(Array.from(pixels));
      return Promise.resolve(made[seen.length - 1]);
    });

    const result = await decodeAnimated(header, createBitmap);

    expect(seen).toEqual([[1, 2, 3, 4], [5, 6, 7, 8]]);
    expect(result.frames).toEqual(made);
    expect(result.delays).toEqual([100, 250]);
    expect([result.width, result.height]).toEqual([1, 1]);
    result.close();
    expect(made[0].close).toHaveBeenCalledTimes(1);
    expect(made[1].close).toHaveBeenCalledTimes(1);
  });

  it("closes the frames that resolve after a sibling frame fails, and rejects", async () => {
    const header = animatedHeader([[1, 1, 1, 1], [2, 2, 2, 2], [3, 3, 3, 3]], [100, 100, 100]);
    const early = bitmap();
    const late = deferred<ReturnType<typeof bitmap>>();
    const createBitmap = vi
      .fn<(px: Uint8ClampedArray<ArrayBuffer>) => Promise<ReturnType<typeof bitmap>>>()
      .mockResolvedValueOnce(early)
      .mockRejectedValueOnce(new Error("frame 2 failed"))
      .mockReturnValueOnce(late.promise);

    const settled = decodeAnimated(header, createBitmap);
    const outcome = expect(settled).rejects.toThrow("frame 2 failed");
    const lateBitmap = bitmap();
    late.resolve(lateBitmap);
    await outcome;

    expect(early.close).toHaveBeenCalledTimes(1);
    expect(lateBitmap.close).toHaveBeenCalledTimes(1);
  });
});
