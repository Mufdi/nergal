import type { LaunchQueue } from "@/lib/launchQueue";
import type { GridUpdate } from "@/lib/types";

export class LaunchDroppedError extends Error {}

export interface SpawnReport {
  queued: boolean;
  checkLive(): void;
  started(): void;
  output(update: GridUpdate): void;
}

export interface GatedSpawnOptions {
  key: string;
  gated: boolean;
  queue: Pick<LaunchQueue, "isQueued" | "claimNow" | "turn" | "started" | "settled" | "drop">;
  pending: Set<string>;
  body: (report: SpawnReport) => Promise<void>;
  onFailure: (err: unknown) => void;
}

export function gridHasText(update: GridUpdate): boolean {
  return update.rows.some((row) => row.cells.some((cell) => cell.ch.trim() !== ""));
}

export async function runGatedSpawn(opts: GatedSpawnOptions): Promise<void> {
  const { key, gated, queue, pending, body, onFailure } = opts;
  if (pending.has(key)) return;
  pending.add(key);
  const queued = gated && queue.isQueued(key);
  let released = !gated;
  try {
    // Starting in the same tick when the turn is free keeps the first body
    // from lagging a microtask behind the caller.
    if (gated && !queue.claimNow(key) && !(await queue.turn(key))) throw new LaunchDroppedError();
    await body({
      queued,
      checkLive() {
        if (queued && !queue.isQueued(key)) throw new LaunchDroppedError();
      },
      started() {
        if (gated) queue.started(key);
      },
      output(update) {
        if (released || !gridHasText(update)) return;
        released = true;
        queue.settled(key);
      },
    });
  } catch (err) {
    if (gated) queue.drop(key);
    if (!(err instanceof LaunchDroppedError)) onFailure(err);
  } finally {
    pending.delete(key);
  }
}
