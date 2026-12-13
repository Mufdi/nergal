import { describe, expect, it } from "vitest";
import { appStore } from "@/stores/jotaiStore";
import { configAtom } from "@/stores/config";
import type { Config } from "@/lib/types";
import { applyConfigUpdate, changedConfigKeys } from "@/lib/configMerge";
import { freeModeDisabled } from "@/lib/agentControlSwitches";

const base = appStore.get(configAtom);
const cfg = (over: Partial<Config> = {}): Config => ({ ...base, ...over });

describe("the Settings switch follows a ctl change", () => {
  it("a config:changed that turns agent control on reaches the switch state and unlocks free mode", () => {
    const before = cfg({ agent_control: { enabled: false, free_mode: false } });
    const state = applyConfigUpdate(
      { config: before, baseline: before, rev: 1, loaded: true },
      { rev: 2, config: cfg({ agent_control: { enabled: true, free_mode: false } }) },
    );

    expect(state.config.agent_control).toEqual({ enabled: true, free_mode: false });
    expect(freeModeDisabled(state.config.agent_control ?? { enabled: false, free_mode: false })).toBe(false);
  });

  it("an unsaved edit elsewhere survives and the next Save does not resend the switches", () => {
    const before = cfg({ agent_control: { enabled: false, free_mode: false }, preferred_editor: "" });
    const dirty = { ...before, preferred_editor: "nvim" };
    const state = applyConfigUpdate(
      { config: dirty, baseline: before, rev: 1, loaded: true },
      { rev: 2, config: cfg({ agent_control: { enabled: true, free_mode: true }, preferred_editor: "" }) },
    );

    expect(state.config.preferred_editor).toBe("nvim");
    expect(state.config.agent_control).toEqual({ enabled: true, free_mode: true });
    expect(changedConfigKeys(state.config, state.baseline)).toEqual({ preferred_editor: "nvim" });
  });
});
