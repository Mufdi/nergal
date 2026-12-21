import { describe, expect, it, vi } from "vitest";
import { createDialogFocus } from "./dialogFocus";

const flush = async () => {
  for (let i = 0; i < 5; i++) await Promise.resolve();
};

describe("The dialog takes the keyboard from a focused browser page", () => {
  it("sends the next hold only after the previous hand-back settled", async () => {
    let settleRestore: () => void = () => {};
    const restore = vi.fn(() => new Promise<void>((r) => (settleRestore = r)));
    const hold = vi.fn(() => Promise.resolve(true));
    const dialog = createDialogFocus({ activeWebviewTab: () => "bt-1", hold, restore });

    dialog.open();
    await flush();
    dialog.close();
    dialog.open();
    await flush();

    expect(restore).toHaveBeenCalledTimes(1);
    expect(hold).toHaveBeenCalledTimes(1);

    settleRestore();
    await flush();

    expect(hold).toHaveBeenCalledTimes(2);
  });
});
