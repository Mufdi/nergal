import { describe, expect, it, vi } from "vitest";
import type { ResolvedPath } from "@/lib/openFileTab";
import {
  clickRoute,
  handleDeferredPath,
  openTerminalUri,
  shouldForwardDeferred,
  type ClickCandidate,
  type DeferredPathDeps,
  type OpenUriDeps,
} from "./linkClick";

const base = { osc8Uri: null, ctrl: false, shift: false, candidate: null, altScreen: false };
const cand = (kind: ClickCandidate["kind"], cached: ClickCandidate["cached"]): ClickCandidate => ({ kind, cached });

describe("clickRoute", () => {
  it("prefers an OSC 8 link over a detected candidate, with or without Ctrl", () => {
    const osc8Uri = "https://a.test/";
    const candidate = cand("url", "unknown");
    expect(clickRoute({ ...base, osc8Uri, candidate })).toEqual({ route: "open-osc8", consumed: true });
    expect(clickRoute({ ...base, osc8Uri, candidate, ctrl: true })).toEqual({ route: "open-osc8", consumed: true });
  });

  it.each([
    ["url", cand("url", "unknown")],
    ["file URI", cand("fileuri", "unknown")],
    ["cached path hit", cand("path", "hit")],
  ])("opens a Ctrl+clicked %s and consumes it, even in alt screen", (_label, candidate) => {
    for (const altScreen of [false, true]) {
      expect(clickRoute({ ...base, ctrl: true, candidate, altScreen })).toEqual({
        route: "open-detected",
        consumed: true,
      });
    }
  });

  it("defers a Ctrl+clicked path that has no cached answer", () => {
    expect(clickRoute({ ...base, ctrl: true, candidate: cand("path", "unknown") }).route).toBe("defer-path");
  });

  it("treats a cached path miss as no candidate", () => {
    const candidate = cand("path", "miss");
    expect(clickRoute({ ...base, ctrl: true, candidate, altScreen: true }).route).toBe("forward-to-app");
    expect(clickRoute({ ...base, ctrl: true, candidate, altScreen: false }).route).toBe("none");
  });

  it("leaves a plain click on a candidate to the app in alt screen and to nobody outside it", () => {
    const candidate = cand("url", "unknown");
    expect(clickRoute({ ...base, candidate, altScreen: true }).route).toBe("forward-to-app");
    expect(clickRoute({ ...base, candidate, altScreen: false }).route).toBe("none");
  });

  it("Shift bypasses a detected link", () => {
    const args = { ...base, ctrl: true, shift: true, candidate: cand("url", "unknown") };
    expect(clickRoute({ ...args, altScreen: true }).route).toBe("forward-to-app");
    expect(clickRoute({ ...args, altScreen: false }).route).toBe("none");
  });

  it("forwards a click with no candidate only in alt screen", () => {
    expect(clickRoute({ ...base, altScreen: true }).route).toBe("forward-to-app");
    expect(clickRoute({ ...base, altScreen: false }).route).toBe("none");
  });
});

describe("shouldForwardDeferred", () => {
  const ok = { stillRegistered: true, isAltScreenNow: true, clickSeqAtClick: 3, clickSeqNow: 3 };

  it("forwards when the entry is alive, still in alt screen and no newer click arrived", () => {
    expect(shouldForwardDeferred(ok)).toBe(true);
  });

  it.each([
    ["the entry is gone", { stillRegistered: false }],
    ["alt screen ended before the answer", { isAltScreenNow: false }],
    ["another mousedown happened", { clickSeqNow: 4 }],
  ])("does not forward when %s", (_label, over) => {
    expect(shouldForwardDeferred({ ...ok, ...over })).toBe(false);
  });
});

const resolved: ResolvedPath = { path: "/work/proj/src/a.ts", rel: "src/a.ts", alias: "/work/proj/src/a.ts", line: 12 };

describe("handleDeferredPath", () => {
  const ctx = {
    token: "src/a.ts:12",
    ownerSessionId: "owner-1",
    cell: { row: 4, col: 9 },
    modifiers: { ctrl: true, shift: false, alt: false },
    clickSeqAtClick: 7,
  };

  function deps(answer: ResolvedPath | null, over: Partial<DeferredPathDeps> = {}) {
    const calls = {
      mouse: [] as unknown[],
      opened: [] as unknown[],
      cached: [] as unknown[],
      resolveArgs: [] as unknown[],
    };
    const d: DeferredPathDeps = {
      resolve: async (owner, token) => {
        calls.resolveArgs.push([owner, token]);
        return answer;
      },
      isStillRegistered: () => true,
      isAltScreenNow: () => true,
      clickSeqNow: () => 7,
      sendMouseButton: (kind, cell, modifiers) => calls.mouse.push([kind, cell, modifiers]),
      openFileTab: (args) => calls.opened.push(args),
      cachePut: (token, value) => calls.cached.push([token, value]),
      ...over,
    };
    return { d, calls };
  }

  it("Ctrl+click on a path-shaped word that is not a file", async () => {
    const { d, calls } = deps(null);
    await handleDeferredPath(ctx, d);
    expect(calls.mouse).toEqual([
      ["press", ctx.cell, ctx.modifiers],
      ["release", ctx.cell, ctx.modifiers],
    ]);
    expect(calls.opened).toEqual([]);
  });

  it("Ctrl+click on a path before the check answers", async () => {
    expect(clickRoute({ ...base, ctrl: true, candidate: cand("path", "unknown"), altScreen: true }).route).toBe(
      "defer-path",
    );
    const hit = deps(resolved);
    await handleDeferredPath(ctx, hit.d);
    expect(hit.calls.opened).toEqual([{ resolved, sessionId: "owner-1", line: 12 }]);
    expect(hit.calls.mouse).toEqual([]);
    const miss = deps(null);
    await handleDeferredPath(ctx, miss.d);
    expect(miss.calls.opened).toEqual([]);
    expect(miss.calls.mouse).toEqual([
      ["press", ctx.cell, { ctrl: true, shift: false, alt: false }],
      ["release", ctx.cell, { ctrl: true, shift: false, alt: false }],
    ]);
  });

  it("does nothing on a miss outside alt screen", async () => {
    const { d, calls } = deps(null, { isAltScreenNow: () => false });
    await handleDeferredPath(ctx, d);
    expect(calls.mouse).toEqual([]);
    expect(calls.opened).toEqual([]);
  });

  it("Existing relative path with line opens in the app", async () => {
    const { d, calls } = deps(resolved);
    await handleDeferredPath(ctx, d);
    expect(calls.resolveArgs).toEqual([["owner-1", "src/a.ts:12"]]);
    expect(calls.opened).toEqual([{ resolved, sessionId: "owner-1", line: 12 }]);
    expect(calls.mouse).toEqual([]);
  });

  it("replaces the cache entry with the fresh answer", async () => {
    const hit = deps(resolved);
    await handleDeferredPath(ctx, hit.d);
    expect(hit.calls.cached).toEqual([["src/a.ts:12", resolved]]);
    const miss = deps(null);
    await handleDeferredPath(ctx, miss.d);
    expect(miss.calls.cached).toEqual([["src/a.ts:12", null]]);
  });
});

describe("openTerminalUri", () => {
  function setup(answer: ResolvedPath | null = resolved) {
    const shellOpen = vi.fn();
    const resolveFile = vi.fn(async () => answer);
    const openFileTab = vi.fn();
    const warn = vi.fn();
    const deps: OpenUriDeps = { shellOpen, resolveFile, openFileTab, warn };
    return { deps, shellOpen, resolveFile, openFileTab, warn };
  }
  const ctx = { ownerSessionId: "owner-1", isFreeShell: false };

  it.each([
    ["https://a.test", "https://a.test/"],
    ["HTTP://a.test", "http://a.test/"],
    ["mailto:me@a.test", "mailto:me@a.test"],
  ])("Allowed schemes open: hands %s to the shell as %s", async (uri, normalized) => {
    const t = setup();
    await openTerminalUri(uri, ctx, t.deps);
    expect(t.shellOpen.mock.calls).toEqual([[normalized]]);
    expect(t.warn).not.toHaveBeenCalled();
  });

  it.each(["tel:+1555", "javascript:alert(1)", "ssh://host"])("Other schemes are refused: warns once and opens nothing for %s", async (uri) => {
    const t = setup();
    await openTerminalUri(uri, ctx, t.deps);
    expect(t.warn).toHaveBeenCalledTimes(1);
    expect(t.shellOpen).not.toHaveBeenCalled();
    expect(t.resolveFile).not.toHaveBeenCalled();
  });

  it("Allowed scheme opens", async () => {
    const t = setup();
    await openTerminalUri("https://example.com", ctx, t.deps);
    expect(t.shellOpen.mock.calls).toEqual([["https://example.com/"]]);
  });

  it("Other scheme does nothing", async () => {
    const t = setup();
    await openTerminalUri("tel:+1555", ctx, t.deps);
    expect(t.shellOpen).not.toHaveBeenCalled();
    expect(t.openFileTab).not.toHaveBeenCalled();
  });

  it("A file URI opens inside Nergal", async () => {
    const t = setup();
    await openTerminalUri("file:///work/proj/src/a.ts", ctx, t.deps);
    expect(t.resolveFile.mock.calls).toEqual([["owner-1", "/work/proj/src/a.ts"]]);
    expect(t.openFileTab.mock.calls).toEqual([[{ resolved, sessionId: "owner-1", line: 12 }]]);
    expect(t.shellOpen).not.toHaveBeenCalled();
  });

  it("opens nothing when the file check finds no file", async () => {
    const t = setup(null);
    await openTerminalUri("file:///work/proj/src/a.ts", ctx, t.deps);
    expect(t.openFileTab).not.toHaveBeenCalled();
    expect(t.shellOpen).not.toHaveBeenCalled();
  });

  it("Click opens the link", async () => {
    const uri = "https://example.com/docs";
    expect(clickRoute({ ...base, osc8Uri: uri })).toEqual({ route: "open-osc8", consumed: true });
    const t = setup();
    await openTerminalUri(uri, ctx, t.deps);
    expect(t.shellOpen.mock.calls).toEqual([[uri]]);
  });

  it("Ctrl+click opens a URL", async () => {
    const uri = "https://example.com/a";
    for (const altScreen of [false, true]) {
      expect(clickRoute({ ...base, ctrl: true, candidate: cand("url", "unknown"), altScreen })).toEqual({
        route: "open-detected",
        consumed: true,
      });
    }
    const t = setup();
    await openTerminalUri(uri, ctx, t.deps);
    expect(t.shellOpen.mock.calls).toEqual([[uri]]);
  });

  it("Scheme case is normalized", async () => {
    const t = setup();
    await openTerminalUri("HTTP://a.test", ctx, t.deps);
    expect(t.shellOpen.mock.calls).toEqual([["http://a.test/"]]);
  });

  it("Malformed percent escape is refused", async () => {
    const t = setup();
    await openTerminalUri("file:///work/a%zz.ts", ctx, t.deps);
    expect(t.warn).toHaveBeenCalledTimes(1);
    expect(t.shellOpen).not.toHaveBeenCalled();
    expect(t.resolveFile).not.toHaveBeenCalled();
    expect(t.openFileTab).not.toHaveBeenCalled();
  });

  it("Remote file host is refused", async () => {
    const t = setup();
    await openTerminalUri("file://other-host/etc/passwd", ctx, t.deps);
    expect(t.shellOpen).not.toHaveBeenCalled();
    expect(t.resolveFile).not.toHaveBeenCalled();
    expect(t.openFileTab).not.toHaveBeenCalled();
  });

  it("warns once and never resolves a file URI in a free shell", async () => {
    const t = setup();
    await openTerminalUri("file:///work/proj/src/a.ts", { ownerSessionId: "free", isFreeShell: true }, t.deps);
    expect(t.warn).toHaveBeenCalledTimes(1);
    expect(t.resolveFile).not.toHaveBeenCalled();
    expect(t.openFileTab).not.toHaveBeenCalled();
  });
});
