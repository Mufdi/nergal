// API assumed: linearVerbZone({ targetInLinear, targetInPanel, hasSelectedRow })
// from "./linearTabVerb" returning { inLinearZone, inPanelZone } | null (null = ignore the key).
import { describe, expect, it } from "vitest";
import { linearVerbZone, resolveLinearTabVerb } from "./linearTabVerb";

const NO_MODS = { ctrl: false, alt: false, meta: false, shift: false };

function resolveT(
  zone: { inLinearZone: boolean; inPanelZone: boolean },
  over: { detailIssueId?: string | null; selectedRowId?: string | null } = {},
) {
  return resolveLinearTabVerb({
    code: "KeyT",
    mods: NO_MODS,
    inField: false,
    detailIssueId: null,
    selectedRowId: null,
    ...zone,
    ...over,
  });
}

describe("linearVerbZone", () => {
  it("accepts a target inside the linear zone (modal)", () => {
    expect(
      linearVerbZone({ targetInLinear: true, targetInPanel: false, hasSelectedRow: false }),
    ).toEqual({ inLinearZone: true, inPanelZone: false });
  });

  it("accepts a target inside the linear zone of the panel list", () => {
    expect(
      linearVerbZone({ targetInLinear: true, targetInPanel: true, hasSelectedRow: true }),
    ).toEqual({ inLinearZone: true, inPanelZone: true });
  });

  it("accepts list focus on the panel wrapper when a row is selected", () => {
    expect(
      linearVerbZone({ targetInLinear: false, targetInPanel: true, hasSelectedRow: true }),
    ).toEqual({ inLinearZone: true, inPanelZone: true });
  });

  it("ignores the panel zone without a selected row (issue tab, other panel tabs)", () => {
    expect(
      linearVerbZone({ targetInLinear: false, targetInPanel: true, hasSelectedRow: false }),
    ).toBeNull();
  });

  it("ignores targets outside both zones even with a selected row", () => {
    expect(
      linearVerbZone({ targetInLinear: false, targetInPanel: false, hasSelectedRow: true }),
    ).toBeNull();
    expect(
      linearVerbZone({ targetInLinear: false, targetInPanel: false, hasSelectedRow: false }),
    ).toBeNull();
  });
});

describe("linearVerbZone + resolveLinearTabVerb", () => {
  it("KeyT from list focus with a selected row opens that row's issue as a tab", () => {
    const zone = linearVerbZone({
      targetInLinear: false,
      targetInPanel: true,
      hasSelectedRow: true,
    });
    expect(zone).not.toBeNull();
    expect(resolveT(zone!, { selectedRowId: "A" })).toEqual({ id: "A", fromModal: false });
  });

  it("KeyT from the panel zone without a selected row resolves to nothing", () => {
    const zone = linearVerbZone({
      targetInLinear: false,
      targetInPanel: true,
      hasSelectedRow: false,
    });
    expect(zone).toBeNull();
  });

  it("KeyT inside the modal converts the modal issue", () => {
    const zone = linearVerbZone({
      targetInLinear: true,
      targetInPanel: false,
      hasSelectedRow: false,
    });
    expect(resolveT(zone!, { detailIssueId: "B" })).toEqual({ id: "B", fromModal: true });
  });
});
