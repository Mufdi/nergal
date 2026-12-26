import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { applyConfigUpdate, type ConfigUpdate } from "@/lib/configMerge";
import type { Config } from "@/lib/types";

const invoke = vi.hoisted(() => vi.fn());

vi.mock("@/lib/tauri", () => ({
  invoke,
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

interface PendingSave {
  patch: Partial<Config>;
  resolve: () => void;
  reject: (err: Error) => void;
}

import { configAtom, configBaselineAtom, configLoadedAtom, configRevAtom } from "@/stores/config";
import { appStore } from "@/stores/jotaiStore";
import { applyTextSize } from "@/stores/textSize";

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));
const initialConfig = appStore.get(configAtom);
const queue: PendingSave[] = [];
// The store is shared by the tests, and the merge drops a revision it has already seen.
let rev = 0;

/// The app's real press path and config merge against a backend whose saves settle only when told to.
function app() {
  let disk: Config = { ...initialConfig, terminal_font_size: 13 };
  rev += 1;
  appStore.set(configAtom, disk);
  appStore.set(configBaselineAtom, disk);
  appStore.set(configRevAtom, rev);
  appStore.set(configLoadedAtom, true);

  const written: number[] = [];
  let unsettled = 0;
  let mostUnsettled = 0;
  invoke.mockReset();
  invoke.mockImplementation((cmd: string, args: { config: Partial<Config> }) => {
    if (cmd !== "save_config") return Promise.resolve(undefined);
    mostUnsettled = Math.max(mostUnsettled, ++unsettled);
    return new Promise<void>((resolve, reject) => {
      queue.push({
        patch: args.config,
        resolve: () => {
          unsettled -= 1;
          resolve();
        },
        reject: (err) => {
          unsettled -= 1;
          reject(err);
        },
      });
    });
  });

  // What the `config:changed` listener of App.tsx does with an event.
  function echo(update: ConfigUpdate) {
    const next = applyConfigUpdate(
      {
        config: appStore.get(configAtom),
        baseline: appStore.get(configBaselineAtom),
        rev: appStore.get(configRevAtom),
        loaded: true,
      },
      update,
    );
    appStore.set(configAtom, next.config);
    appStore.set(configBaselineAtom, next.baseline);
    appStore.set(configRevAtom, next.rev);
  }

  function write(patch: Partial<Config>) {
    disk = { ...disk, ...patch };
    rev += 1;
    if (patch.terminal_font_size !== undefined) written.push(patch.terminal_font_size);
    return { rev, config: disk };
  }

  return {
    press: () => applyTextSize("increase", null, "terminal"),
    shown: () => appStore.get(configAtom).terminal_font_size,
    queue,
    written,
    mostUnsettled: () => mostUnsettled,
    echo,
    write,
    external: (size: number) => echo(write({ terminal_font_size: size })),
    /// Writes the oldest save, delivers its echo and then answers the call.
    async land() {
      const save = queue.shift()!;
      echo(write(save.patch));
      save.resolve();
      await flush();
    },
    async drain() {
      while (queue.length > 0) await this.land();
    },
  };
}

beforeEach(() => {
  vi.spyOn(console, "error").mockImplementation(() => {});
});

// A save left open by a failing test would keep its key pending for the next one.
afterEach(async () => {
  while (queue.length > 0) {
    queue.shift()!.resolve();
    await flush();
  }
});

describe("text size saves against their own echoes", () => {
  it("held presses are not undone by late echoes", async () => {
    const t = app();

    t.press();
    t.press();
    await t.land();
    expect(t.shown()).toBe(15);

    t.press();
    t.press();
    await t.drain();

    expect(t.shown()).toBe(17);
    expect(t.written.slice(-1)[0]).toBe(17);
    expect(t.written).toEqual([...t.written].sort((a, b) => a - b));
    expect(t.mostUnsettled()).toBe(1);
  });

  it("an external value that lands after the last own save wins", async () => {
    const t = app();

    t.press();
    t.press();
    await t.land();
    expect(t.shown()).toBe(15);

    // The outside write reaches the screen before the last save is answered.
    const last = t.queue.shift()!;
    const own = t.write(last.patch);
    const outside = t.write({ terminal_font_size: 20 });
    t.echo(own);
    t.echo(outside);
    last.resolve();
    await flush();
    await t.drain();

    expect(t.shown()).toBe(20);
  });

  it("a failed save releases the key", async () => {
    const t = app();

    t.press();
    t.press();
    await t.land();
    expect(t.shown()).toBe(15);

    t.queue.shift()!.reject(new Error("disk full"));
    await flush();
    await t.drain();
    t.external(20);
    expect(t.shown()).toBe(20);

    t.press();
    await t.drain();
    expect([t.shown(), t.written.slice(-1)[0]]).toEqual([21, 21]);
  });
});
