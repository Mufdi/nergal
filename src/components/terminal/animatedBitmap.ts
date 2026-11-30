import type { CachedBitmap, ImageHeader } from "./imageCache";

export interface AnimatedBitmap extends CachedBitmap {
  frames: CachedBitmap[];
  delays: number[];
}

export type CreateFrameBitmap = (
  pixels: Uint8ClampedArray<ArrayBuffer>,
  width: number,
  height: number,
) => Promise<CachedBitmap>;

export function decodeAnimated(header: ImageHeader, _createBitmap: CreateFrameBitmap): Promise<AnimatedBitmap> {
  return Promise.resolve({ width: header.width, height: header.height, frames: [], delays: [], close() {} });
}
