export interface LaunchQueueOptions {
  timeoutMs: number;
  setTimer: (fn: () => void, ms: number) => unknown;
  clearTimer: (handle: unknown) => void;
  onChange: (waitingIds: string[]) => void;
}

export interface LaunchQueue {
  enqueue(ids: string[]): void;
  isQueued(id: string): boolean;
  queued(): string[];
  turn(id: string): Promise<boolean>;
  started(id: string): void;
  settled(id: string): void;
  drop(id: string): void;
}

export function createLaunchQueue(_opts: LaunchQueueOptions): LaunchQueue {
  return {
    enqueue: () => {},
    isQueued: () => false,
    queued: () => [],
    turn: () => Promise.resolve(true),
    started: () => {},
    settled: () => {},
    drop: () => {},
  };
}
