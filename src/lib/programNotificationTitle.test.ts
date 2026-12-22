import { describe, expect, it } from "vitest";
import { programNotificationTitle } from "./paneLabelText";

describe("programNotificationTitle", () => {
  it("always prefixes the session name so a program cannot pose as Nergal", () => {
    expect(programNotificationTitle("auth-fix", "Claude Code")).toBe("auth-fix · Claude Code");
  });

  it("uses the session name alone when the program sent no title", () => {
    expect(programNotificationTitle("auth-fix", null)).toBe("auth-fix");
    expect(programNotificationTitle("auth-fix", "auth-fix")).toBe("auth-fix");
  });

  it("strips hidden and bidi characters from the program title", () => {
    expect(programNotificationTitle("s", "a\u202Eb\u0007c")).toBe("s · abc");
  });

  it("falls back to Terminal without a session name", () => {
    expect(programNotificationTitle(undefined, "x")).toBe("Terminal · x");
  });
});
