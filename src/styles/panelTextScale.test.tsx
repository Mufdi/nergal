// @vitest-environment happy-dom
import { render } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { afterEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async () => undefined),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

import appSource from "@/App.tsx?raw";
import clickupDetail from "@/components/clickup/ClickUpTaskDetail.tsx?raw";
import filesChip from "@/components/git/chips/FilesChip.tsx?raw";
import linearDetail from "@/components/linear/LinearTaskDetail.tsx?raw";
import vaultDetail from "@/components/linear/LinearVaultDetail.tsx?raw";
import { MarkdownView } from "@/components/plan/MarkdownView";
import { Button } from "@/components/ui/button";
import { Textarea } from "@/components/ui/textarea";
import zenMode from "@/components/zen/ZenMode.tsx?raw";
import { configAtom } from "@/stores/config";
import css from "@/styles/globals.css?raw";

const componentSources = import.meta.glob<string>(["/src/components/**/*.{ts,tsx}", "/src/lib/panelRowClasses.ts", "!/src/**/*.test.*"], {
  query: "?raw",
  import: "default",
  eager: true,
});

interface Rule {
  selectors: string[];
  decls: Map<string, string>;
  media: string[];
  layer: string | null;
  order: number;
}

function splitSelectors(prelude: string): string[] {
  const parts: string[] = [];
  let depth = 0;
  let current = "";
  for (let i = 0; i < prelude.length; i += 1) {
    const ch = prelude[i];
    if (ch === "\\") {
      current += ch + prelude[++i];
      continue;
    }
    if (ch === "(" || ch === "[") depth += 1;
    if (ch === ")" || ch === "]") depth -= 1;
    if (ch === "," && depth === 0) {
      parts.push(current.trim());
      current = "";
    } else current += ch;
  }
  parts.push(current.trim());
  return parts;
}

function parse(source: string): Rule[] {
  const text = source.replace(/\/\*[\s\S]*?\*\//g, "");
  const rules: Rule[] = [];
  let pos = 0;

  function block(selectors: string[], media: string[], layer: string | null): Map<string, string> {
    const decls = new Map<string, string>();
    let chunk = "";
    const declare = () => {
      const colon = chunk.indexOf(":");
      if (colon > 0 && !chunk.trimStart().startsWith("@")) {
        decls.set(chunk.slice(0, colon).trim(), chunk.slice(colon + 1).trim());
      }
      chunk = "";
    };
    while (pos < text.length) {
      const ch = text[pos++];
      if (ch === "\\") chunk += ch + text[pos++];
      else if (ch === ";") declare();
      else if (ch === "}") break;
      else if (ch !== "{") chunk += ch;
      else {
        const prelude = chunk.trim();
        chunk = "";
        if (prelude.startsWith("@media")) {
          add(selectors, block(selectors, [...media, prelude], layer), [...media, prelude], layer);
        } else if (prelude.startsWith("@layer")) {
          block(selectors, media, prelude.slice(6).trim());
        } else if (prelude.startsWith("@")) {
          block([], media, layer);
        } else {
          const nested = splitSelectors(prelude).flatMap((child) =>
            selectors.length === 0
              ? [child]
              : selectors.map((parent) => (child.includes("&") ? child.replaceAll("&", parent) : `${parent} ${child}`)),
          );
          add(nested, block(nested, media, layer), media, layer);
        }
      }
    }
    declare();
    return decls;
  }

  function add(selectors: string[], decls: Map<string, string>, media: string[], layer: string | null) {
    if (selectors.length > 0 && decls.size > 0) rules.push({ selectors, decls, media, layer, order: rules.length });
  }

  block([], [], null);
  return rules;
}

const rules = parse(css);
const scopedRules = rules.filter((r) => r.selectors.some((s) => s.includes("data-text-scope")));

function specificity(selector: string): number {
  const plain = selector.replace(/:where\([^)]*\)/g, "").replace(/\\./g, "x");
  const ids = plain.match(/#[\w-]+/g)?.length ?? 0;
  const classes = plain.match(/\[[^\]]*\]|\.[\w-]+|(?<!:):[\w-]+/g)?.length ?? 0;
  return ids * 100 + classes * 10;
}

/// The winning scoped declaration for an element, by specificity and then source order.
function declared(el: Element, prop: string, { pseudo = "", wide = true } = {}): string | null {
  let best: { value: string; spec: number; order: number } | null = null;
  for (const rule of scopedRules) {
    const value = rule.decls.get(prop);
    if (value === undefined) continue;
    if (!rule.media.every((m) => wide && /min-width:\s*(48rem|768px)|width\s*>=\s*(48rem|768px)/.test(m))) continue;
    if (rule.layer !== null && rule.layer !== "utilities") continue;
    for (const selector of rule.selectors) {
      const element = selector.match(/(?<!\\)::[\w-]+$/)?.[0] ?? "";
      if (element !== pseudo) continue;
      const spec = specificity(selector);
      // Inside the utilities layer a single class would only tie with the utility.
      if (rule.layer === "utilities" && spec < 20) continue;
      if (!el.matches(selector.slice(0, selector.length - element.length))) continue;
      if (!best || spec > best.spec || (spec === best.spec && rule.order > best.order)) {
        best = { value, spec, order: rule.order };
      }
    }
  }
  return best?.value ?? null;
}

function px(value: string | null, scale: number, scope: Element): number | null {
  if (value === null) return null;
  const named = /^var\((--text-[\w]+)\)$/.exec(value);
  if (named) return px(declared(scope, named[1]), scale, scope);
  const factors = value
    .replace(/var\(--panel-text-scale(\s*,\s*1)?\)/g, String(scale))
    .replace(/calc|[()]/g, "")
    .split("*")
    .map((factor) => {
      const [, amount, unit] = /^\s*([\d.]+)(px|rem)?\s*$/.exec(factor) ?? [];
      return Number(amount) * (unit === "rem" ? 16 : 1);
    });
  return Math.round(factors.reduce((a, b) => a * b, 1) * 100) / 100;
}

const NAMED = /(?:^|\s)text-(xs|sm|base|lg)(?=\s|$)/;

/// Drawn font size of an element that a scoped rule reaches; null when the scale leaves it alone.
function fontSize(el: Element, scale: number, options?: { pseudo?: string; wide?: boolean }): number | null {
  const scope = el.closest("[data-text-scope='panel']") ?? el;
  const direct = declared(el, "font-size", options);
  if (direct !== null) return px(direct, scale, scope);
  const named = NAMED.exec(el.getAttribute("class") ?? "");
  return named ? px(declared(scope, `--text-${named[1]}`), scale, scope) : null;
}

function dom(html: string) {
  document.body.innerHTML = html;
  return (id: string) => document.getElementById(id)!;
}

const scope = (inner: string) => `<div id="scope" data-text-scope="panel">${inner}</div>`;

afterEach(() => {
  document.body.innerHTML = "";
});

describe("right panel text scale", () => {
  it("Panel text scales and other text does not", () => {
    const el = dom(`${scope('<div id="md" class="text-[12px]"></div>')}
      <aside><span id="sidebar" class="text-[11px]"></span></aside>
      <div data-slot="dialog-content"><span id="settings" class="text-[11px]"></span></div>`);

    expect(fontSize(el("md"), 1)).toBe(12);
    expect(fontSize(el("md"), 1.5)).toBe(18);
    expect(fontSize(el("sidebar"), 1.5)).toBeNull();
    expect(fontSize(el("settings"), 1.5)).toBeNull();

    const unscoped = rules.filter(
      (r) =>
        [...r.decls.values()].some((v) => v.includes("--panel-text-scale")) &&
        !r.selectors.every((s) => s.includes("data-text-scope") || s.includes(".annotatable-plan")),
    );
    expect(unscoped.map((r) => r.selectors)).toEqual([]);

    // Code text is sized by the editor themes, which no class rule reaches. The scratchpad is not in scope.
    const editors = Object.entries(componentSources).filter(
      ([path, source]) => !path.includes("/scratchpad/") && /fontSize:\s*"[\d.]+px"/.test(source),
    );
    expect(editors.map(([path]) => path)).toEqual([]);
    expect(componentSources["/src/components/editor/CodeEditor.tsx"]).toContain("calc(12px * var(--panel-text-scale, 1))");

    // The writer runs at import, so a panel without an editor scales only if App loads it.
    expect(appSource).toContain('"./stores/textScaleVariable"');
  });

  it("Commit box, placeholder and small button", () => {
    const commitClasses = /data-git-commit-textarea[\s\S]*?className="([^"]+)"/.exec(filesChip)![1];
    render(
      <div data-text-scope="panel">
        <Textarea aria-label="commit" className={commitClasses} />
        <Button className="gap-1.5" size="sm">
          Finish in-progress merge
        </Button>
      </div>,
    );
    const commit = document.querySelector("textarea")!;
    const button = document.querySelector("button")!;

    expect([fontSize(commit, 1), fontSize(commit, 1.5)]).toEqual([14, 21]);
    const placeholder = { pseudo: "::placeholder" };
    expect([fontSize(commit, 1, placeholder), fontSize(commit, 1.5, placeholder)]).toEqual([10, 15]);
    expect([fontSize(button, 1), fontSize(button, 1.5)]).toEqual([12.8, 19.2]);
    // Below the breakpoint the md: rule must not apply.
    expect(fontSize(commit, 1, { wide: false })).toBe(11);
  });

  it("Floating detail and full view follow the scale", () => {
    for (const source of [linearDetail, vaultDetail, clickupDetail, zenMode]) {
      expect(source).toContain('data-text-scope="panel"');
    }
    const el = dom(`
      <div data-focus-zone="linear" data-text-scope="panel" class="contents"><span id="detail" class="text-[10px]"></span></div>
      <div data-zen-view data-text-scope="panel"><div id="diff" class="text-[10px] leading-[18px]"></div></div>`);

    expect(fontSize(el("detail"), 1.5)).toBe(15);
    expect(fontSize(el("diff"), 1.5)).toBe(15);
    const scopeEl = el("diff").parentElement!;
    expect(px(declared(el("diff"), "line-height"), 1, scopeEl)).toBe(18);
    expect(px(declared(el("diff"), "line-height"), 1.5, scopeEl)).toBe(27);
  });

  it("Reading width follows the text", () => {
    const store = createStore();
    store.set(configAtom, (cfg) => ({ ...cfg, reading_mode_markdown: true }));
    const { container } = render(
      <Provider store={store}>
        <div data-text-scope="panel">
          <MarkdownView content="Note" />
        </div>
      </Provider>,
    );
    const column = container.querySelector('[class*="max-w-[100ch]"]')!;

    expect(column.classList.contains("mx-auto")).toBe(true);
    // 100ch is measured in the column's own font, so the width grows by the same ratio as the text.
    expect((720 * fontSize(column, 1.5)!) / fontSize(column, 1)!).toBe(1080);
    expect(declared(column, "max-width")).toBeNull();
  });
});

const escapeClass = (token: string) => token.replace(/[^\w-]/g, "\\$&");

function ruleIndex(token: string): number {
  const needle = `.${escapeClass(token)}`;
  return scopedRules.findIndex(
    (r) =>
      r.decls.has(token.includes("leading-") ? "line-height" : "font-size") &&
      r.selectors.some((s) => {
        const at = s.indexOf(needle);
        return at >= 0 && !/[\w\\-]/.test(s[at + needle.length] ?? "");
      }),
  );
}

describe("guard: size classes used by panel components", () => {
  const found = (pattern: RegExp) => [
    ...new Set(Object.values(componentSources).flatMap((source) => [...source.matchAll(pattern)].map((m) => m[1]))),
  ];
  const arbitrary = found(/(?<=[\s"'`])((?:[\w-]+:)*(?:text-\[[\d.]+(?:px|rem)\]|leading-\[18px\]))/g);
  const named = found(/(?<=[\s"'`])(?:[\w-]+:)*text-(xs|sm|base|lg|xl|\dxl)(?=[\s"'`])/g);

  it("finds the classes it guards", () => {
    expect(arbitrary).toEqual(expect.arrayContaining(["text-[10px]", "text-[0.8rem]", "placeholder:text-[10px]"]));
    expect(named).toEqual(expect.arrayContaining(["xs", "sm"]));
  });

  it("every arbitrary size class has a scoped rule", () => {
    expect(arbitrary.filter((token) => ruleIndex(token) < 0)).toEqual([]);
  });

  it("every md: size has a scoped rule in its media query, after the arbitrary rules", () => {
    const lastArbitrary = Math.max(...arbitrary.map(ruleIndex));
    for (const token of found(/(?<=[\s"'`])(md:text-(?:xs|sm|base|lg))(?=[\s"'`])/g)) {
      const index = ruleIndex(token);
      expect(index, token).toBeGreaterThan(lastArbitrary);
      expect(scopedRules[index]?.media.join(), token).toMatch(/48rem|768px/);
    }
  });

  it("every named size has a scoped variable that does not reference itself", () => {
    const scopeEl = dom(scope(""))("scope");
    for (const size of named) {
      const value = declared(scopeEl, `--text-${size}`);
      expect(value ?? "", size).toContain("var(--panel-text-scale");
      expect(value ?? "", size).not.toContain(`var(--text-${size}`);
    }
    expect(px(declared(scopeEl, "font-size"), 1.5, scopeEl)).toBe(24);
  });

  // The filler of a one-sided diff row has to stay as high as the text line beside it.
  it("a fixed 18px height beside 18px lines scales with them", () => {
    const rowSources = Object.values(componentSources).filter((source) => source.includes("leading-[18px]"));
    const fillers = rowSources.flatMap((source) => source.match(/(?<=[\s"'`])h-\[18px\](?=[\s"'`])/g) ?? []);
    if (fillers.length === 0) {
      // Split cells stretch to their row, so a fixed height there would stop following the text.
      const diffRow = componentSources["/src/components/diff/DiffRow.tsx"];
      expect(diffRow).toBeDefined();
      expect(diffRow).not.toMatch(/(?<![\w-])h-\[/);
      return;
    }
    const filler = dom(scope('<div id="filler" class="h-[18px]"></div>'))("filler");
    const scopeEl = filler.parentElement!;
    expect(px(declared(filler, "height"), 1, scopeEl)).toBe(18);
    expect(px(declared(filler, "height"), 1.5, scopeEl)).toBe(27);
  });

  it("the annotation labels scale", () => {
    const labels = rules.filter((r) => r.selectors.some((s) => s.startsWith(".annotatable-plan") && s.endsWith("::after")));
    const sizes = labels.flatMap((r) => r.decls.get("font-size") ?? []);
    expect(sizes).toHaveLength(2);
    for (const size of sizes) expect(size).toContain("var(--panel-text-scale");
  });
});
