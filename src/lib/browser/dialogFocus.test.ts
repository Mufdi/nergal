import { describe, expect, it, vi } from "vitest";
import { createDialogFocus } from "./dialogFocus";

const flush = async () => {
  for (let i = 0; i < 5; i++) await Promise.resolve();
};

function rig(opts: { tab?: string | null; hold?: () => Promise<boolean> } = {}) {
  const tab = opts.tab === undefined ? "bt-1" : opts.tab;
  const hold = vi.fn(opts.hold ?? (() => Promise.resolve(true)));
  const restore = vi.fn();
  const dialog = createDialogFocus({ activeWebviewTab: () => tab, hold, restore });
  return { dialog, hold, restore };
}

describe("The dialog takes the keyboard from a focused browser page", () => {
  it("holds the active tab once on open", async () => {
    const { dialog, hold } = rig();
    dialog.open();
    await flush();
    expect(hold).toHaveBeenCalledTimes(1);
    expect(hold).toHaveBeenCalledWith("bt-1");
  });

  it("does not hold again when the queue advances to the next dialog", async () => {
    const { dialog, hold } = rig();
    dialog.open();
    dialog.open();
    await flush();
    dialog.open();
    expect(hold).toHaveBeenCalledTimes(1);
  });

  it("restores once on close when the hold took focus", async () => {
    const { dialog, restore } = rig();
    dialog.open();
    await flush();
    dialog.close();
    await flush();
    expect(restore).toHaveBeenCalledTimes(1);
    expect(restore).toHaveBeenCalledWith("bt-1");
  });

  it("never restores when the page did not hold focus", async () => {
    const { dialog, restore } = rig({ hold: () => Promise.resolve(false) });
    dialog.open();
    await flush();
    dialog.close();
    await flush();
    expect(restore).not.toHaveBeenCalled();
  });

  it("never restores when the hold rejects", async () => {
    const { dialog, restore } = rig({ hold: () => Promise.reject(new Error("boom")) });
    dialog.open();
    await flush();
    dialog.close();
    await flush();
    expect(restore).not.toHaveBeenCalled();
  });

  it("never holds nor restores without an active browser tab", async () => {
    const { dialog, hold, restore } = rig({ tab: null });
    dialog.open();
    await flush();
    dialog.close();
    await flush();
    expect(hold).not.toHaveBeenCalled();
    expect(restore).not.toHaveBeenCalled();
  });

  it("restores after a close that happens before the hold resolves", async () => {
    let resolveHold: (v: boolean) => void = () => {};
    const { dialog, restore } = rig({
      hold: () => new Promise<boolean>((r) => (resolveHold = r)),
    });
    dialog.open();
    dialog.close();
    await flush();
    expect(restore).not.toHaveBeenCalled();
    resolveHold(true);
    await flush();
    expect(restore).toHaveBeenCalledTimes(1);
    expect(restore).toHaveBeenCalledWith("bt-1");
  });

  it("does nothing on close without a prior open", async () => {
    const { dialog, hold, restore } = rig();
    dialog.close();
    await flush();
    expect(hold).not.toHaveBeenCalled();
    expect(restore).not.toHaveBeenCalled();
  });

  it("holds again on an open after a close", async () => {
    const { dialog, hold, restore } = rig();
    dialog.open();
    await flush();
    dialog.close();
    await flush();
    dialog.open();
    await flush();
    expect(hold).toHaveBeenCalledTimes(2);
    dialog.close();
    await flush();
    expect(restore).toHaveBeenCalledTimes(2);
  });
});
