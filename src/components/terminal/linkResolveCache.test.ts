import { describe, expect, it } from "vitest";
import { createResolveCache } from "./linkResolveCache";

function setup() {
  const clock = { t: 1_000 };
  const cache = createResolveCache<string>({ now: () => clock.t });
  return { clock, cache };
}

describe("createResolveCache", () => {
  it("serves a hit for 10 seconds", () => {
    const { clock, cache } = setup();
    cache.put("k", "v");
    clock.t += 9_999;
    expect(cache.get("k")).toEqual({ state: "hit", value: "v" });
    clock.t += 2;
    expect(cache.get("k")).toEqual({ state: "unknown" });
  });

  it("serves a miss for 5 seconds", () => {
    const { clock, cache } = setup();
    cache.put("k", null);
    clock.t += 4_999;
    expect(cache.get("k")).toEqual({ state: "miss" });
    clock.t += 2;
    expect(cache.get("k")).toEqual({ state: "unknown" });
  });

  it("lets a fresh miss replace a cached hit", () => {
    const { cache } = setup();
    cache.put("k", "v");
    cache.put("k", null);
    expect(cache.get("k")).toEqual({ state: "miss" });
  });

  it("evicts the oldest entry on the 201st insert", () => {
    const { cache } = setup();
    for (let i = 0; i <= 200; i += 1) cache.put(`k${i}`, `v${i}`);
    expect(cache.get("k0")).toEqual({ state: "unknown" });
    expect(cache.get("k1")).toEqual({ state: "hit", value: "v1" });
    expect(cache.get("k200")).toEqual({ state: "hit", value: "v200" });
  });

  it("shares one in-flight call between two requests for a key", async () => {
    const { cache } = setup();
    let calls = 0;
    const fetch = async () => {
      calls += 1;
      return "v";
    };
    const [a, b] = await Promise.all([cache.request("k", fetch), cache.request("k", fetch)]);
    expect([a, b, calls]).toEqual(["v", "v", 1]);
  });
});
