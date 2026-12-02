import { describe, it, expect } from "vitest";
import { CODEX_HOOK_NOTICE_TEXT } from "@/lib/codexHookNoticeCopy";

describe("CODEX_HOOK_NOTICE_TEXT", () => {
  it.each(["/hooks", "[features]"])("mentions %s", (fragment) => {
    expect(CODEX_HOOK_NOTICE_TEXT).toContain(fragment);
  });

  it("does not tell the user to relaunch Nergal", () => {
    expect(CODEX_HOOK_NOTICE_TEXT).not.toContain("relaunch Nergal");
  });
});
