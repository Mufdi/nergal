import { describe, expect, it } from "vitest";
import reasons from "@/lib/ctl/frontend-reasons.json";
import { runCtlRequest } from "@/lib/ctl/runRequest";

const sources = import.meta.glob(["./*.ts", "!./*.test.ts"], {
  query: "?raw",
  import: "default",
  eager: true,
}) as Record<string, string>;

describe("the shared window reason list", () => {
  it("lets zone_required through runCtlRequest", async () => {
    const reply = await runCtlRequest(
      {
        probe: () => {
          const error = new Error("needs a zone");
          error.name = "zone_required";
          throw error;
        },
      },
      { id: "1", command: "probe", args: {} },
    );

    expect(reply).toEqual({ ok: false, error: { reason: "zone_required", message: "needs a zone" } });
  });

  it("holds every reason the handlers refuse with", () => {
    const used = new Set<string>();
    for (const text of Object.values(sources)) {
      for (const match of text.matchAll(/refuse\(\s*"([a-z_]+)"/g)) used.add(match[1]);
    }

    expect(used.size).toBeGreaterThan(5);
    for (const reason of used) expect(reasons, reason).toContain(reason);
  });
});
