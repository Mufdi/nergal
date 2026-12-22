import { describe, expect, it } from "vitest";
import { peerDetail } from "@/lib/agentActivityPeer";

describe("peerDetail", () => {
  it("labels the recorded process of the caller", () => {
    expect(peerDetail("unattributed (inside Nergal): /usr/bin/zsh (pid 4)")).toBe(
      "Process: unattributed (inside Nergal): /usr/bin/zsh (pid 4)",
    );
  });

  it("shows nothing for a row without a recorded peer", () => {
    expect(peerDetail(null)).toBeNull();
    expect(peerDetail(undefined)).toBeNull();
    expect(peerDetail("  ")).toBeNull();
  });
});
