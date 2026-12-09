import { describe, it, expect } from "vitest";
import { sidebarRowHints } from "@/lib/sidebarHints";

describe("sidebarRowHints clear chats", () => {
  it("lists X as clear chats", () => {
    expect(sidebarRowHints()).toContainEqual({ keys: ["x"], label: "clear chats" });
  });
});
