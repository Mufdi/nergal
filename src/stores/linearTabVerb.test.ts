// API assumed: resolveLinearTabVerb({ code, mods: { ctrl, alt, meta, shift }, inField,
// inLinearZone, inPanelZone, detailIssueId, selectedRowId }) from "./linearTabVerb"
// returning { id, fromModal } | null.
import { describe, expect, it } from "vitest";
import { resolveLinearTabVerb, type LinearTabVerbInput } from "./linearTabVerb";

const NO_MODS = { ctrl: false, alt: false, meta: false, shift: false };

function input(over: Partial<LinearTabVerbInput> = {}): LinearTabVerbInput {
  return {
    code: "KeyT",
    mods: NO_MODS,
    inField: false,
    inLinearZone: true,
    inPanelZone: false,
    detailIssueId: null,
    selectedRowId: null,
    ...over,
  };
}

describe("resolveLinearTabVerb", () => {
  it("T on a panel row opens that row without touching a modal", () => {
    expect(
      resolveLinearTabVerb(input({ inPanelZone: true, selectedRowId: "A" })),
    ).toEqual({ id: "A", fromModal: false });
  });

  it("T on a panel row wins over an open floating detail", () => {
    expect(
      resolveLinearTabVerb(
        input({ inPanelZone: true, selectedRowId: "A", detailIssueId: "B" }),
      ),
    ).toEqual({ id: "A", fromModal: false });
  });

  it("T in the panel with no selected row falls back to the open detail", () => {
    expect(
      resolveLinearTabVerb(input({ inPanelZone: true, detailIssueId: "B" })),
    ).toEqual({ id: "B", fromModal: false });
  });

  it("T inside the floating detail converts the modal issue", () => {
    expect(
      resolveLinearTabVerb(input({ detailIssueId: "A", selectedRowId: "B" })),
    ).toEqual({ id: "A", fromModal: true });
  });

  it("T inside the modal with no detail id falls back to the selected row", () => {
    expect(resolveLinearTabVerb(input({ selectedRowId: "B" }))).toEqual({
      id: "B",
      fromModal: true,
    });
  });

  it("returns null when there is no issue to open", () => {
    expect(resolveLinearTabVerb(input())).toBeNull();
    expect(resolveLinearTabVerb(input({ inPanelZone: true }))).toBeNull();
  });

  it("T is ignored while typing", () => {
    expect(
      resolveLinearTabVerb(input({ inField: true, detailIssueId: "A" })),
    ).toBeNull();
  });

  it.each(["ctrl", "alt", "shift", "meta"] as const)(
    "T with %s is ignored",
    (mod) => {
      expect(
        resolveLinearTabVerb(
          input({ detailIssueId: "A", mods: { ...NO_MODS, [mod]: true } }),
        ),
      ).toBeNull();
    },
  );

  it("is ignored outside the linear zone", () => {
    expect(
      resolveLinearTabVerb(
        input({ inLinearZone: false, inPanelZone: true, selectedRowId: "A" }),
      ),
    ).toBeNull();
  });

  it.each(["KeyS", "KeyW", "KeyP", "KeyB", "KeyR", "KeyC", "Enter"])(
    "other key %s returns null",
    (code) => {
      expect(
        resolveLinearTabVerb(input({ code, detailIssueId: "A" })),
      ).toBeNull();
    },
  );
});
