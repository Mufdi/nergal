import { describe, expect, it } from "vitest";
import { createDestroyEpochs } from "./entryLifecycle";

describe("createDestroyEpochs", () => {
  it("marks an epoch stale once its session is destroyed", () => {
    const epochs = createDestroyEpochs();
    const before = epochs.current("s1");
    expect(epochs.isStale("s1", before)).toBe(false);
    epochs.bump("s1");
    expect(epochs.isStale("s1", before)).toBe(true);
    expect(epochs.isStale("s1", epochs.current("s1"))).toBe(false);
  });

  it("does not affect other sessions", () => {
    const epochs = createDestroyEpochs();
    const other = epochs.current("s2");
    epochs.bump("s1");
    expect(epochs.isStale("s2", other)).toBe(false);
  });
});
