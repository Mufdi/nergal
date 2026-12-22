// @vitest-environment happy-dom
import { act, cloneElement, createElement, type ReactElement, type ReactNode } from "react";
import { createRoot, type Root } from "react-dom/client";
import { createStore, Provider } from "jotai";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@/lib/tauri", () => ({
  invoke,
  listen: () => Promise.resolve(() => {}),
  subscribe: () => () => {},
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@tauri-apps/plugin-shell", () => ({ open: vi.fn() }));
vi.mock("@/components/git/chips/ChipStrip", () => ({ ChipStrip: () => null }));
vi.mock("@/components/git/chips/FilesChip", () => ({ FilesChip: () => null }));
// The badge wording lives in its tooltip, which the real component mounts only on hover.
vi.mock("@/components/ui/tooltip", () => ({
  Tooltip: ({ children }: { children: ReactNode }) => createElement("span", { "data-tip-root": "" }, children),
  TooltipTrigger: ({ render, children }: { render: ReactElement; children: ReactNode }) =>
    cloneElement(render, { "data-tip-trigger": "" } as Record<string, string>, children),
  TooltipContent: ({ children }: { children: ReactNode }) => createElement("span", { "data-tip": "" }, children),
}));

import { GitPanel } from "@/components/git/GitPanel";
import { prInfoMapAtom } from "@/stores/git";
import { workspacesAtom, type Session, type Workspace } from "@/stores/workspace";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

type Sid = "s1" | "s2";
interface Pr {
  number: number;
  title: string;
  state: string;
  url: string;
}
interface Checks {
  pr_number: number;
  passing: number;
  failing: number;
  pending: number;
  total: number;
}
interface Read {
  sessionId: Sid;
  settled: boolean;
  epoch: number;
  resolve: (checks: Checks | null) => void;
  reject: (error: unknown) => void;
}

const pr = (number: number, state = "OPEN"): Pr => ({ number, title: "t", state, url: `u${number}` });

function checks(prNumber: number, counts: Partial<Checks>): Checks {
  const { passing = 0, failing = 0, pending = 0 } = counts;
  return { pr_number: prNumber, passing, failing, pending, total: passing + failing + pending };
}

function session(id: Sid): Session {
  return {
    id,
    name: id,
    workspace_id: "w1",
    worktree_path: "/wt",
    worktree_branch: "feat",
    merge_target: "main",
    status: "idle",
    created_at: 0,
    updated_at: 0,
  };
}

let host: HTMLElement;
let root: Root;
let store: ReturnType<typeof createStore>;
let prs: Record<Sid, Pr | null>;
let reads: Read[];
let screen: Sid;
let epoch: number;

function setup(): void {
  prs = { s1: null, s2: null };
  reads = [];
  screen = "s1";
  epoch = 0;
  invoke.mockReset();
  invoke.mockImplementation((command: string, args: { sessionId: Sid }) => {
    if (command === "get_pr_status") return Promise.resolve(prs[args.sessionId]);
    if (command === "poll_pr_checks") {
      return new Promise<Checks | null>((resolve, reject) => {
        const read: Read = {
          sessionId: args.sessionId,
          settled: false,
          epoch,
          resolve: (value) => {
            read.settled = true;
            resolve(value);
          },
          reject: (error) => {
            read.settled = true;
            reject(error);
          },
        };
        reads.push(read);
      });
    }
    if (command === "get_session_git_info") return Promise.resolve({ branch: "feat", dirty: false, ahead: 0 });
    if (command === "has_pending_merge") return Promise.resolve(false);
    return Promise.resolve([]);
  });
  store = createStore();
  const workspace: Workspace = {
    id: "w1",
    name: "w",
    repo_path: "/r",
    sessions: [session("s1"), session("s2")],
    created_at: 0,
    is_git: true,
  };
  store.set(workspacesAtom, [workspace]);
  host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
}

function teardown(): void {
  act(() => root.unmount());
  host.remove();
}

function writePr(sessionId: Sid, value: Pr | null): void {
  prs[sessionId] = value;
  store.set(prInfoMapAtom, (prev) => ({ ...prev, [sessionId]: { data: value, fetchedAt: Date.now() } }));
}

async function setPr(sessionId: Sid, value: Pr | null): Promise<void> {
  const before = prs[sessionId];
  if (sessionId === screen && (before?.number !== value?.number || before?.state !== value?.state)) epoch += 1;
  await act(async () => writePr(sessionId, value));
}

async function show(sessionId: Sid): Promise<void> {
  if (sessionId !== screen) epoch += 1;
  screen = sessionId;
  await act(async () => {
    root.render(createElement(Provider, { store }, createElement(GitPanel, { sessionId })));
  });
}

async function nextPoll(): Promise<void> {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(20_000);
  });
}

function latestRead(sessionId: Sid): Read {
  const read = reads.filter((r) => r.sessionId === sessionId && !r.settled).slice(-1)[0];
  if (!read) throw new Error(`no pending checks read for ${sessionId}`);
  return read;
}

async function answer(read: Read, value: Checks | null): Promise<void> {
  await act(async () => read.resolve(value));
}

async function fail(read: Read): Promise<void> {
  await act(async () => read.reject(new Error("gh pr checks failed: HTTP 502: Bad Gateway")));
}

function badge(): { tooltip: string; tone: string } | null {
  const found = [...host.querySelectorAll("[data-tip]")].filter((el) =>
    /checks passing|failing \/|pending/.test(el.textContent ?? ""),
  );
  if (found.length === 0) return null;
  expect(found).toHaveLength(1);
  const trigger = found[0].parentElement?.querySelector("[data-tip-trigger]");
  const tone = /text-(green|red|yellow)-400/.exec(trigger?.getAttribute("class") ?? "")?.[1] ?? "";
  return { tooltip: found[0].textContent ?? "", tone };
}

const prPill = (number: number): boolean => (host.textContent ?? "").includes(`PR #${number}`);

async function showS1WithPassingBadge(): Promise<void> {
  writePr("s1", pr(12));
  await show("s1");
  await answer(latestRead("s1"), checks(12, { passing: 2 }));
  expect(badge()?.tooltip).toBe("2 checks passing");
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(5_000_000);
  setup();
});

afterEach(() => {
  teardown();
  vi.useRealTimers();
});

describe("CI status indicator next to PR pill", () => {
  it("Passing state", async () => {
    writePr("s1", pr(12));
    await show("s1");
    await answer(latestRead("s1"), checks(12, { passing: 3 }));

    expect(badge()).toEqual({ tooltip: "3 checks passing", tone: "green" });
  });

  it("Failing state", async () => {
    writePr("s1", pr(12));
    await show("s1");
    await answer(latestRead("s1"), checks(12, { passing: 1, failing: 2, pending: 1 }));

    expect(badge()).toEqual({ tooltip: "2 failing / 4 total", tone: "red" });
  });

  it("Pending state", async () => {
    writePr("s1", pr(12));
    await show("s1");
    await answer(latestRead("s1"), checks(12, { passing: 1, pending: 2 }));

    expect(badge()).toEqual({ tooltip: "2 pending", tone: "yellow" });
  });

  it("Indicator hidden when no PR", async () => {
    await showS1WithPassingBadge();

    await setPr("s1", null);

    expect(badge()).toBeNull();
  });

  it("Checks of another session are not shown", async () => {
    writePr("s2", pr(30));
    await showS1WithPassingBadge();

    await show("s2");
    expect(prPill(30)).toBe(true);
    expect(badge()).toBeNull();
    await fail(latestRead("s2"));

    expect(badge()).toBeNull();
  });

  it("A late checks response does not cross sessions", async () => {
    writePr("s1", pr(12));
    writePr("s2", pr(30));
    await show("s1");
    const late = latestRead("s1");
    await show("s2");
    await answer(latestRead("s2"), checks(30, { passing: 2, failing: 1 }));
    expect(badge()?.tooltip).toBe("1 failing / 3 total");

    await answer(late, checks(12, { passing: 2 }));

    expect(badge()?.tooltip).toBe("1 failing / 3 total");
  });

  it("Checks of another PR of the same session are ignored", async () => {
    await showS1WithPassingBadge();

    await nextPoll();
    await answer(latestRead("s1"), checks(30, { passing: 2, failing: 1 }));

    expect(prPill(12)).toBe(true);
    expect(badge()?.tooltip).toBe("2 checks passing");
  });

  it("The badge leaves with its PR", async () => {
    await showS1WithPassingBadge();

    await setPr("s1", pr(30));
    expect(badge()).toBeNull();
    await fail(latestRead("s1"));

    expect(badge()).toBeNull();
  });

  it("A merged PR has no badge", async () => {
    writePr("s1", pr(12));
    await show("s1");
    await answer(latestRead("s1"), checks(12, { pending: 1 }));
    expect(badge()?.tooltip).toBe("1 pending");

    await setPr("s1", pr(12, "MERGED"));
    await nextPoll();

    expect(prPill(12)).toBe(true);
    expect(badge()).toBeNull();
  });

  it("A failed checks read keeps the badge of the same PR", async () => {
    await showS1WithPassingBadge();

    await nextPoll();
    await fail(latestRead("s1"));

    expect(badge()?.tooltip).toBe("2 checks passing");
  });

  it("A read without an open PR removes the badge", async () => {
    writePr("s1", pr(12));
    await show("s1");
    await answer(latestRead("s1"), checks(12, { pending: 1 }));
    expect(badge()?.tooltip).toBe("1 pending");

    await nextPoll();
    await answer(latestRead("s1"), null);

    expect(prPill(12)).toBe(true);
    expect(badge()).toBeNull();
  });

  it("An older checks response does not replace a newer one", async () => {
    writePr("s1", pr(12));
    await show("s1");
    const older = latestRead("s1");
    await nextPoll();
    await answer(latestRead("s1"), checks(12, { passing: 2, failing: 1 }));
    expect(badge()?.tooltip).toBe("1 failing / 3 total");

    await answer(older, checks(12, { passing: 2 }));

    expect(badge()?.tooltip).toBe("1 failing / 3 total");
  });

  it("an older checks response does not bring back a removed badge", async () => {
    writePr("s1", pr(12));
    await show("s1");
    const older = latestRead("s1");
    await nextPoll();
    await answer(latestRead("s1"), null);

    await answer(older, checks(12, { passing: 2 }));

    expect(badge()).toBeNull();
  });
});

function mulberry32(seed: number): () => number {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

// One distinct count per (session, PR), so a badge names the entry it came from.
const PASSING: Record<string, number> = { "s1:12": 112, "s1:30": 130, "s2:12": 212, "s2:30": 230 };

describe("CI badge invariant", () => {
  it("shows only the checks the backend confirmed for the session and PR on screen (seeded sequences)", async () => {
    let shown = 0;
    let removals = 0;
    let stale = 0;
    for (let seed = 1; seed <= 40; seed += 1) {
      teardown();
      setup();
      const random = mulberry32(seed);
      const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)];
      const confirmed = new Set<string>();
      // Position in `reads` of the newest read of each session that answered.
      const answeredUpTo: Record<Sid, number> = { s1: -1, s2: -1 };
      writePr("s1", pr(12));
      writePr("s2", pr(30));
      await show("s1");

      for (let step = 0; step < 30; step += 1) {
        const before = { badge: badge(), epoch };
        const pending = reads.filter((r) => !r.settled);
        const roll = random();
        let answered: { read: Read; reported: number } | null = null;
        let noOpenPr: { read: Read; latest: boolean } | null = null;
        let outdated = false;
        if (roll < 0.15) {
          await show(screen === "s1" ? "s2" : "s1");
        } else if (roll < 0.3) {
          await setPr(pick(["s1", "s2"] as const), pick([pr(12), pr(30), pr(12, "MERGED"), null]));
        } else if (roll < 0.45 || pending.length === 0) {
          await nextPoll();
        } else {
          const read = pick(pending);
          const outcome = random();
          if (outcome < 0.2) {
            await fail(read);
          } else {
            const index = reads.indexOf(read);
            const latest = reads.filter((r) => r.sessionId === read.sessionId).slice(-1)[0] === read;
            outdated = index < answeredUpTo[read.sessionId];
            answeredUpTo[read.sessionId] = Math.max(index, answeredUpTo[read.sessionId]);
            if (outcome < 0.35) {
              if (!outdated) noOpenPr = { read, latest };
              if (latest) {
                for (const key of [...confirmed]) {
                  if (key.startsWith(`${read.sessionId}:`)) confirmed.delete(key);
                }
              }
              await answer(read, null);
            } else {
              const onScreen = prs[read.sessionId]?.number ?? 12;
              const reported = random() < 0.6 ? onScreen : pick([12, 30]);
              if (!outdated) confirmed.add(`${read.sessionId}:${reported}`);
              await answer(read, checks(reported, { passing: PASSING[`${read.sessionId}:${reported}`] }));
              if (latest) answered = { read, reported };
            }
          }
        }

        const where = `seed ${seed}, step ${step}`;
        const current = prs[screen];
        const key = current?.state === "OPEN" ? `${screen}:${current.number}` : null;
        const now = badge();
        if (now) {
          shown += 1;
          expect(key, `${where}: badge without an open PR`).not.toBeNull();
          expect(now.tooltip, `${where}: checks of ${key}`).toBe(`${PASSING[key ?? ""]} checks passing`);
          expect(confirmed.has(key ?? ""), `${where}: never confirmed`).toBe(true);
        }
        if (outdated) {
          stale += 1;
          expect(now, `${where}: an outdated response changed the badge`).toEqual(before.badge);
        }
        const removedHere = noOpenPr?.read.sessionId === screen;
        if (removedHere && before.badge) removals += 1;
        if (removedHere && noOpenPr?.latest) {
          expect(now, `${where}: badge kept after a read without an open PR`).toBeNull();
        }
        if (before.badge && before.epoch === epoch && !removedHere) {
          expect(now, `${where}: badge lost without a change on screen`).toEqual(before.badge);
        }
        if (
          answered &&
          answered.read.epoch === epoch &&
          answered.read.sessionId === screen &&
          key === `${screen}:${answered.reported}`
        ) {
          expect(now?.tooltip, `${where}: confirmed checks not shown`).toBe(`${PASSING[key]} checks passing`);
        }
      }
    }
    expect(shown).toBeGreaterThan(50);
    expect(removals).toBeGreaterThan(5);
    expect(stale).toBeGreaterThan(20);
    // 1200 panel steps take about 1 s alone and passed the 5 s default beside a cargo build.
  }, 30_000);
});
