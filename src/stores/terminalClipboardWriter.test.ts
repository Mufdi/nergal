import { describe, expect, it } from "vitest";
import { clipboardNotice } from "./terminalClipboard";

describe("clipboardNotice with a named writer", () => {
  it("names the session that wrote to the clipboard", () => {
    const { toast } = clipboardNotice({}, "copied", 0, "auth-fix");
    expect(toast).toMatchObject({ message: "auth-fix wrote to the clipboard", type: "success" });
  });

  it("does not share dedupe between writers or with the anonymous copy toast", () => {
    const a = clipboardNotice({}, "copied", 0, "a");
    const b = clipboardNotice(a.next, "copied", 100, "b");
    expect(b.toast).toMatchObject({ message: "b wrote to the clipboard" });
    const anon = clipboardNotice(b.next, "copied", 200);
    expect(anon.toast).toMatchObject({ message: "Copied to clipboard" });
    expect(clipboardNotice(anon.next, "copied", 300, "a").toast).toBeNull();
  });
});
