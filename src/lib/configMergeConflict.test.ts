import { describe, it, expect } from "vitest";
import { appStore } from "@/stores/jotaiStore";
import { configAtom } from "@/stores/config";
import type { Config } from "@/lib/types";
import { applyConfigUpdate, changedConfigKeys, mergeConfigChange } from "@/lib/configMerge";

const base = appStore.get(configAtom);
const cfg = (over: Partial<Config> = {}): Config => ({ ...base, ...over });

describe("mergeConfigChange when the user edited the same key", () => {
  it("a key that changed on disk overwrites an unsaved local edit", () => {
    const current = cfg({ notification_level: "waiting" });
    const baseline = cfg({ notification_level: "all" });
    const disk = cfg({ notification_level: "none" });
    expect(mergeConfigChange(current, baseline, disk).notification_level).toBe("none");
  });

  it("the following Save does not send the overwritten key", () => {
    const state = applyConfigUpdate(
      { config: cfg({ notification_level: "waiting" }), baseline: cfg({ notification_level: "all" }), rev: 1, loaded: true },
      { rev: 2, config: cfg({ notification_level: "none" }) },
    );
    expect(changedConfigKeys(state.config, state.baseline)).toEqual({});
  });

  it("an unsaved theme choice gives way to theme.set", () => {
    const current = cfg({ theme_mode: "v1-light" });
    const baseline = cfg({ theme_mode: "v1-dark" });
    const disk = cfg({ theme_mode: "v1-dark-soft" });
    expect(mergeConfigChange(current, baseline, disk).theme_mode).toBe("v1-dark-soft");
  });

  it("a key unchanged on disk keeps the unsaved edit", () => {
    const current = cfg({ preferred_editor: "nvim" });
    const baseline = cfg({ preferred_editor: "" });
    expect(mergeConfigChange(current, baseline, cfg({ preferred_editor: "" })).preferred_editor).toBe("nvim");
  });
});
