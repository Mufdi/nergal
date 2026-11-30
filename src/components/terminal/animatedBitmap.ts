import { headerFrameCount, type CachedBitmap, type ImageHeader } from "./imageCache";

export interface AnimatedBitmap extends CachedBitmap {
  frames: CachedBitmap[];
  delays: number[];
}

export type CreateFrameBitmap = (
  pixels: Uint8ClampedArray<ArrayBuffer>,
  width: number,
  height: number,
) => Promise<CachedBitmap>;

const COUNT_BYTES = 4;

export async function decodeAnimated(header: ImageHeader, createBitmap: CreateFrameBitmap): Promise<AnimatedBitmap> {
  const { buffer, byteOffset } = header.body;
  const count = headerFrameCount(header);
  const frameBytes = header.width * header.height * 4;
  const framesStart = byteOffset + COUNT_BYTES;

  const settled = await Promise.allSettled(
    Array.from({ length: count }, (_, i) =>
      createBitmap(new Uint8ClampedArray(buffer, framesStart + i * frameBytes, frameBytes), header.width, header.height),
    ),
  );

  const frames: CachedBitmap[] = [];
  let failure: { reason: unknown } | null = null;
  for (const r of settled) {
    if (r.status === "fulfilled") frames.push(r.value);
    else failure ??= { reason: r.reason };
  }
  if (failure) {
    for (const f of frames) f.close();
    throw failure.reason;
  }

  const view = new DataView(buffer);
  const delaysStart = framesStart + count * frameBytes;
  const delays = Array.from({ length: count }, (_, i) => view.getUint32(delaysStart + i * 4, true));
  return {
    width: header.width,
    height: header.height,
    frames,
    delays,
    close() {
      for (const f of frames) f.close();
    },
  };
}
