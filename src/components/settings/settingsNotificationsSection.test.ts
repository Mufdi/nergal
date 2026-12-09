import { describe, it, expect } from "vitest";
import { SETTINGS_CATEGORIES } from "@/components/settings/SettingsPanel";
import panelSrc from "@/components/settings/SettingsPanel.tsx?raw";

describe("settings notifications section", () => {
  it("lists Notifications under the interface category", () => {
    const interfaceCategory = SETTINGS_CATEGORIES.find((c) => c.id === "interface");
    expect(interfaceCategory).toBeDefined();
    const section = interfaceCategory!.sections.find((s) => s.id === "notifications");
    expect(section?.label).toBe("Notifications");
  });

  it("renders the level control from a component other than AppearanceSection", () => {
    const controlAt = panelSrc.indexOf('id="setting-notification_level"');
    expect(controlAt).toBeGreaterThan(-1);
    const owner = [...panelSrc.slice(0, controlAt).matchAll(/^function (\w+)/gm)].pop()?.[1];
    expect(owner).toBeDefined();
    expect(owner).not.toBe("AppearanceSection");
  });

  it("mounts that component only for the notifications section", () => {
    const controlAt = panelSrc.indexOf('id="setting-notification_level"');
    const owner = [...panelSrc.slice(0, controlAt).matchAll(/^function (\w+)/gm)].pop()?.[1];
    const mount = new RegExp(`activeSection === "notifications" && \\(?\\s*<${owner}\\b`);
    expect(panelSrc).toMatch(mount);
  });
});
