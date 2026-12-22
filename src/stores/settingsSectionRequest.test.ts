import { describe, expect, it } from "vitest";
import { appStore } from "./jotaiStore";
import { consumeSettingsSectionRequestAtom, settingsSectionRequestAtom } from "./config";

describe("settingsSectionRequestAtom", () => {
  it("is consumed once and cleared", () => {
    appStore.set(settingsSectionRequestAtom, "mcp");

    const first = appStore.set(consumeSettingsSectionRequestAtom);
    const second = appStore.set(consumeSettingsSectionRequestAtom);

    expect(first).toBe("mcp");
    expect(second).toBeNull();
    expect(appStore.get(settingsSectionRequestAtom)).toBeNull();
  });

  it("returns null when nothing was requested", () => {
    appStore.set(settingsSectionRequestAtom, null);

    expect(appStore.set(consumeSettingsSectionRequestAtom)).toBeNull();
  });
});
