import { cssColorToRgb } from "./cssColor";

export function readAnsiTokens(get: (name: string) => string): string[] {
  return Array.from({ length: 16 }, (_, i) => get(`--terminal-ansi-${i}`).trim());
}

export function readAnsiPalette(values: string[]): [number, number, number][] | null {
  if (values.length !== 16) return null;
  const palette: [number, number, number][] = [];
  for (const value of values) {
    const rgb = cssColorToRgb(value);
    if (!rgb) return null;
    palette.push(rgb);
  }
  return palette;
}
