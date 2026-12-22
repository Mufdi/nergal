import { describe, expect, it } from "vitest";
import { clipboardNotice, type ClipboardLastShown } from "./terminalClipboard";

describe("clipboardNotice", () => {
  it("shows one toast per second for copied writes", () => {
    const first = clipboardNotice({}, "copied", 0);
    expect(first.toast).toMatchObject({ message: "Copied to clipboard", type: "success" });

    const second = clipboardNotice(first.next, "copied", 500);
    expect(second.toast).toBeNull();

    const third = clipboardNotice(second.next, "copied", 1100);
    expect(third.toast).toMatchObject({ message: "Copied to clipboard", type: "success" });
  });

  it("words a blocked write as an error and dedupes it apart from copied", () => {
    const copied = clipboardNotice({}, "copied", 0);
    const blocked = clipboardNotice(copied.next, "blocked", 100);
    expect(blocked.toast).toMatchObject({
      message: "Clipboard write blocked: over 1 MiB",
      type: "error",
    });

    const again = clipboardNotice(blocked.next as ClipboardLastShown, "blocked", 600);
    expect(again.toast).toBeNull();
  });
});
