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
  claimNow(id: string): boolean;
  turn(id: string): Promise<boolean>;
  checked(id: string): void;
  started(id: string): void;
  settled(id: string): void;
  drop(id: string): void;
  abandon(id: string): void;
}

export function createLaunchQueue(opts: LaunchQueueOptions): LaunchQueue {
  let waiting: string[] = [];
  let inFlight: string | null = null;
  let timer: unknown = null;
  let checkedId: string | null = null;
  let dropRequested = false;
  const requests = new Map<string, (granted: boolean) => void>();

  const notify = () => opts.onChange([...waiting]);

  const clearTimeoutIfSet = () => {
    if (timer === null) return;
    opts.clearTimer(timer);
    timer = null;
  };

  // The head only advances once its pane asked for the turn, so the order
  // stays the enqueue order even when the panes mount in another one.
  const pump = () => {
    if (inFlight !== null || waiting.length === 0) return;
    const head = waiting[0];
    const grant = requests.get(head);
    if (!grant) return;
    requests.delete(head);
    waiting = waiting.slice(1);
    inFlight = head;
    notify();
    grant(true);
  };

  const release = (id: string) => {
    if (inFlight !== id) return;
    clearTimeoutIfSet();
    inFlight = null;
    checkedId = null;
    dropRequested = false;
    pump();
  };

  // Once the start call is under way a dropped agent still boots, so a hold
  // keeps the next id waiting until that start call resolves. The agent can
  // still be booting afterwards and overlap the next id; that rare window is
  // accepted. A failed start has nothing left to wait for and passes hold = false.
  const remove = (id: string, hold: boolean) => {
    if (inFlight === id) {
      if (hold && checkedId === id) dropRequested = true;
      else release(id);
      return;
    }
    if (!waiting.includes(id)) return;
    waiting = waiting.filter((w) => w !== id);
    requests.get(id)?.(false);
    requests.delete(id);
    notify();
    pump();
  };

  return {
    enqueue(ids) {
      const fresh = ids.filter((id, i) => id !== inFlight && !waiting.includes(id) && ids.indexOf(id) === i);
      if (fresh.length === 0) return;
      waiting = [...waiting, ...fresh];
      notify();
      pump();
    },
    isQueued: (id) => id === inFlight || waiting.includes(id),
    queued: () => (inFlight === null ? [...waiting] : [inFlight, ...waiting]),
    claimNow(id) {
      if (!waiting.includes(id)) return true;
      if (inFlight !== null || waiting[0] !== id) return false;
      requests.get(id)?.(false);
      requests.delete(id);
      waiting = waiting.slice(1);
      inFlight = id;
      notify();
      return true;
    },
    turn(id) {
      if (!waiting.includes(id)) return Promise.resolve(true);
      return new Promise<boolean>((resolve) => {
        requests.get(id)?.(false);
        requests.set(id, resolve);
        pump();
      });
    },
    checked(id) {
      if (inFlight === id) checkedId = id;
    },
    started(id) {
      if (inFlight !== id) return;
      if (dropRequested) {
        // The start call resolved, which ends the hold; the dropped agent may
        // still be booting, so this does not guarantee no overlap.
        release(id);
        return;
      }
      clearTimeoutIfSet();
      timer = opts.setTimer(() => release(id), opts.timeoutMs);
    },
    settled: release,
    drop: (id) => remove(id, true),
    abandon: (id) => remove(id, false),
  };
}
