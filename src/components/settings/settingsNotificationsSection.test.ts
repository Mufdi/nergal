import { describe, it, expect } from "vitest";
import { SETTINGS_CATEGORIES } from "@/components/settings/SettingsPanel";
import { shouldNotify } from "@/lib/notificationPolicy";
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

  it("Change the level", () => {
    expect(panelSrc).toContain('{ value: "none", label: "None" }');
    expect(panelSrc).toContain('invoke("set_notification_level", { level })');
    const plan = { kind: "plan" as const, sessionId: "S1", focused: false, now: 1, lastSent: {} };
    expect(shouldNotify({ ...plan, level: "none" }).send).toBe(false);
    expect(shouldNotify({ ...plan, level: "waiting" }).send).toBe(true);
  });

  it("The waiting option names program notifications", () => {
    expect(panelSrc).toContain('{ value: "waiting", label: "Agent waits or a program notifies" }');
    expect(panelSrc).toContain("lets a program running in any shell notify");
  });
});

it("The AI menu holds the agent and model sections", () => {
  expect(SETTINGS_CATEGORIES.map((c) => c.label)).toEqual(["Environment", "Interface", "AI", "Integrations", "About"]);
  expect(SETTINGS_CATEGORIES.find((c) => c.id === "ai")?.sections.map((s) => s.label)).toEqual([
    "Agents",
    "AI model",
    "Agent control",
    "MCP",
  ]);
});
