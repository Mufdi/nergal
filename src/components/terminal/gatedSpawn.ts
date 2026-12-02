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
  queue: Pick<LaunchQueue, "isQueued" | "turn" | "started" | "settled" | "drop">;
  pending: Set<string>;
  body: (report: SpawnReport) => Promise<void>;
  onFailure: (err: unknown) => void;
}

export function gridHasText(_update: GridUpdate): boolean {
  return false;
}

export async function runGatedSpawn(_opts: GatedSpawnOptions): Promise<void> {}
