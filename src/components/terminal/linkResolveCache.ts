export type CacheLookup<T> = { state: "hit"; value: T } | { state: "miss" } | { state: "unknown" };

export interface ResolveCache<T> {
  get(key: string): CacheLookup<T>;
  put(key: string, value: T | null): void;
  request(key: string, fetch: () => Promise<T | null>): Promise<T | null>;
}

export function createResolveCache<T>(_opts: { now: () => number }): ResolveCache<T> {
  return {
    get: () => ({ state: "unknown" }),
    put: () => {},
    request: (_key, fetch) => fetch(),
  };
}
