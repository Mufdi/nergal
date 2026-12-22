export type CacheLookup<T> = { state: "hit"; value: T } | { state: "miss" } | { state: "unknown" };

export interface ResolveCache<T> {
  get(key: string): CacheLookup<T>;
  put(key: string, value: T | null): void;
  request(key: string, fetch: () => Promise<T | null>): Promise<T | null>;
}

const HIT_TTL_MS = 10_000;
const MISS_TTL_MS = 5_000;
const MAX_ENTRIES = 200;

interface Stored<T> {
  value: T | null;
  expiresAt: number;
}

export function createResolveCache<T>(opts: { now: () => number }): ResolveCache<T> {
  const entries = new Map<string, Stored<T>>();
  const inFlight = new Map<string, Promise<T | null>>();

  return {
    get(key) {
      const stored = entries.get(key);
      if (!stored) return { state: "unknown" };
      if (opts.now() >= stored.expiresAt) {
        entries.delete(key);
        return { state: "unknown" };
      }
      return stored.value === null ? { state: "miss" } : { state: "hit", value: stored.value };
    },
    put(key, value) {
      // Re-inserting moves the key to the end, so eviction stays oldest-inserted.
      entries.delete(key);
      entries.set(key, { value, expiresAt: opts.now() + (value === null ? MISS_TTL_MS : HIT_TTL_MS) });
      while (entries.size > MAX_ENTRIES) {
        const oldest = entries.keys().next().value;
        if (oldest === undefined) break;
        entries.delete(oldest);
      }
    },
    request(key, fetch) {
      const pending = inFlight.get(key);
      if (pending) return pending;
      const promise = fetch().finally(() => {
        inFlight.delete(key);
      });
      inFlight.set(key, promise);
      return promise;
    },
  };
}
