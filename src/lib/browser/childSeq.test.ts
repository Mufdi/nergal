import { beforeEach, describe, expect, it } from "vitest";
import { nextChildSeq, resetChildSeq } from "./childSeq";

describe("nextChildSeq", () => {
  beforeEach(() => resetChildSeq());

  it("increases by one per call", () => {
    const first = nextChildSeq("bt-1");
    expect(nextChildSeq("bt-1")).toBe(first + 1);
    expect(nextChildSeq("bt-1")).toBe(first + 2);
  });

  it("is independent per tab", () => {
    const a1 = nextChildSeq("bt-1");
    nextChildSeq("bt-1");
    nextChildSeq("bt-1");
    const b1 = nextChildSeq("bt-2");
    expect(b1).toBe(a1);
    expect(nextChildSeq("bt-2")).toBe(b1 + 1);
  });
});
