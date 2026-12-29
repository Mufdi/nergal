import { describe, expect, it } from "vitest";
import { THEMES } from "@/lib/themes";
import css from "@/styles/globals.css?raw";

type Vars = Record<string, string>;
type Rgb = [number, number, number];
interface Colour {
  rgb: Rgb;
  alpha: number;
}

const TOKENS = [
  "keyword",
  "string",
  "number",
  "comment",
  "type",
  "function",
  "property",
  "tag",
  "operator",
  "meta",
];
const BASES = ["--diff-add", "--diff-del"];
const REQUIRED = [
  ...TOKENS.map((token) => `--diff-syntax-${token}`),
  ...BASES,
  ...BASES.flatMap((base) => [`${base}-row`, `${base}-gutter`, `${base}-word`]),
];

const RULES = [...css.replace(/\/\*[\s\S]*?\*\//g, "").matchAll(/([^{}]+)\{([^{}]*)\}/g)].map(
  ([, head, body]) => ({
    selectors: head.split(";").pop()!.split(",").map((selector) => selector.trim()),
    vars: Object.fromEntries(
      [...body.matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g)].map(([, name, value]) => [name, value.trim()]),
    ) as Vars,
  }),
);

const declared = (selector: string): Vars =>
  Object.assign({}, ...RULES.filter((rule) => rule.selectors.includes(selector)).map((rule) => rule.vars));

const themeVars = (id: string): Vars => ({
  ...declared(":root"),
  ...declared(`:root[data-theme="${id}"]`),
});

function colour(value: string, vars: Vars): Colour {
  const reference = value.match(/^var\((--[\w-]+)\)$/);
  if (reference) return colour(vars[reference[1]] ?? "", vars);

  const mix = value.match(/^color-mix\(in srgb,\s*(.+?)\s+([\d.]+)%,\s*transparent\)$/);
  if (mix) {
    const base = colour(mix[1], vars);
    return { rgb: base.rgb, alpha: (base.alpha * Number(mix[2])) / 100 };
  }

  const hex = value.match(/^#([0-9a-f]{6}|[0-9a-f]{3})$/i)?.[1];
  if (hex) {
    const full = hex.length === 3 ? [...hex].map((c) => c + c).join("") : hex;
    return { rgb: [0, 2, 4].map((i) => parseInt(full.slice(i, i + 2), 16)) as Rgb, alpha: 1 };
  }

  throw new Error(`unsupported colour: "${value}"`);
}

const over = (top: Colour, below: Rgb): Rgb =>
  top.rgb.map((c, i) => c * top.alpha + below[i] * (1 - top.alpha)) as Rgb;

function luminance(rgb: Rgb): number {
  const [r, g, b] = rgb.map((v) => {
    const c = v / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(text: Colour, background: Rgb): number {
  const [light, dark] = [luminance(over(text, background)), luminance(background)].sort((a, b) => b - a);
  return (light + 0.05) / (dark + 0.05);
}

function failures(id: string): string[] {
  const vars = themeVars(id);
  const missing = REQUIRED.filter((name) => !vars[name]);
  if (missing.length) return [`${id}: not defined: ${missing.join(" ")}`];

  const of = (name: string) => colour(vars[name], vars);
  const card = of("--card").rgb;
  const text = (percent: number): Colour => ({ rgb: of("--foreground").rgb, alpha: percent / 100 });
  const found: string[] = [];
  const check = (what: string, foreground: Colour, background: Rgb) => {
    const ratio = contrast(foreground, background);
    if (ratio < 4.5) found.push(`${id}: ${what} ${ratio.toFixed(2)}`);
  };

  check("line number on context", text(62), card);
  for (const base of BASES) {
    const row = over(of(`${base}-row`), card);
    const gutter = over(of(`${base}-gutter`), row);
    const word = over(of(`${base}-word`), row);
    check(`line number on ${base}-row`, text(70), row);
    check(`line number on ${base}-gutter`, text(70), gutter);
    for (const [name, background] of [
      [`${base}-row`, row],
      [`${base}-word`, word],
    ] as const) {
      check(`code text on ${name}`, text(88), background);
      for (const token of TOKENS) check(`${token} on ${name}`, of(`--diff-syntax-${token}`), background);
    }
  }
  return found;
}

describe("diff colours", () => {
  it("Contrast in all themes", () => {
    expect(THEMES.map((theme) => theme.id)).toContain("v1-light");

    expect(THEMES.flatMap((theme) => failures(theme.id))).toEqual([]);
  });
});
