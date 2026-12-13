import { describe, it, expect } from "vitest";
import { appStore } from "@/stores/jotaiStore";
import { configAtom } from "@/stores/config";
import type { Config } from "@/lib/types";
import {
  applyConfigUpdate,
  changedConfigKeys,
  mergeConfigChange,
  shouldApplyRev,
  type ConfigSyncState,
} from "@/lib/configMerge";

const base = appStore.get(configAtom);
const cfg = (over: Partial<Config> = {}): Config => ({ ...base, ...over });

function freshState(over: Partial<ConfigSyncState> = {}): ConfigSyncState {
  return { config: cfg(), baseline: cfg(), rev: null, loaded: false, ...over };
}

describe("mergeConfigChange", () => {
  it("A ctl write shows in the UI", () => {
    const current = cfg({ theme_mode: "v1-dark" });
    const merged = mergeConfigChange(current, cfg({ theme_mode: "v1-dark" }), cfg({ theme_mode: "v1-light" }));
    expect(merged.theme_mode).toBe("v1-light");
  });

  it("Unsaved edit to another key survives", () => {
    const current = cfg({ preferred_editor: "nvim", panel_glow: false });
    const baseline = cfg({ preferred_editor: "", panel_glow: false });
    const disk = cfg({ preferred_editor: "", panel_glow: true });
    const merged = mergeConfigChange(current, baseline, disk);
    expect(merged.panel_glow).toBe(true);
    expect(merged.preferred_editor).toBe("nvim");
  });

  it("Disk wins on the same key", () => {
    const merged = mergeConfigChange(cfg({ panel_glow: false }), cfg({ panel_glow: false }), cfg({ panel_glow: true }));
    expect(merged.panel_glow).toBe(true);
  });
});

describe("changedConfigKeys", () => {
  it("A backend write is not rolled back by Settings Save", () => {
    const baseline = cfg({ preferred_editor: "", panel_glow: false });
    const current = cfg({ preferred_editor: "code", panel_glow: false });
    expect(changedConfigKeys(current, baseline)).toEqual({ preferred_editor: "code" });
  });

  it("Nothing changed", () => {
    expect(changedConfigKeys(cfg(), cfg())).toEqual({});
  });

  it("compares nested values by content, not identity", () => {
    const baseline = cfg({ agent_overrides: { a: { x: 1 } } as unknown as Config["agent_overrides"] });
    const current = cfg({ agent_overrides: { a: { x: 1 } } as unknown as Config["agent_overrides"] });
    expect(changedConfigKeys(current, baseline)).toEqual({});
  });
});

describe("shouldApplyRev", () => {
  it("applies the first snapshot, even with rev 0", () => {
    expect(shouldApplyRev(null, 0)).toBe(true);
  });

  it("rejects an older rev and accepts a newer one", () => {
    expect(shouldApplyRev(7, 6)).toBe(false);
    expect(shouldApplyRev(7, 8)).toBe(true);
  });

  it("rejects the same rev twice", () => {
    expect(shouldApplyRev(7, 7)).toBe(false);
  });
});

describe("applyConfigUpdate", () => {
  it("First snapshot with rev 0 applies", () => {
    const next = applyConfigUpdate(freshState(), { rev: 0, config: cfg({ theme_mode: "v1-light" }) });
    expect(next.config.theme_mode).toBe("v1-light");
    expect(next.baseline.theme_mode).toBe("v1-light");
    expect(next.rev).toBe(0);
  });

  it("Config-loaded flag follows the first apply", () => {
    const first = applyConfigUpdate(freshState(), { rev: 3, config: cfg({ panel_glow: true }) });
    expect(first.loaded).toBe(true);
    const second = applyConfigUpdate(first, { rev: 4, config: cfg({ panel_glow: false }) });
    expect(second.loaded).toBe(true);
  });

  it("Out-of-order events keep the newest", () => {
    const at7 = applyConfigUpdate(freshState({ rev: 6, loaded: true }), { rev: 7, config: cfg({ panel_glow: true }) });
    expect(at7.rev).toBe(7);
    const after = applyConfigUpdate(at7, { rev: 6, config: cfg({ panel_glow: false }) });
    expect(after.config.panel_glow).toBe(true);
    expect(after.baseline.panel_glow).toBe(true);
    expect(after.rev).toBe(7);
  });

  it("Early event is not overwritten by a late snapshot", () => {
    const afterEvent = applyConfigUpdate(freshState(), { rev: 9, config: cfg({ theme_mode: "v1-light" }) });
    const afterSnapshot = applyConfigUpdate(afterEvent, { rev: 8, config: cfg({ theme_mode: "v1-dark" }) });
    expect(afterSnapshot).toEqual(afterEvent);
  });

  it("keeps an unsaved edit while applying a newer disk value for another key", () => {
    const state = freshState({
      config: cfg({ preferred_editor: "nvim" }),
      baseline: cfg({ preferred_editor: "" }),
      rev: 1,
      loaded: true,
    });
    const next = applyConfigUpdate(state, { rev: 2, config: cfg({ preferred_editor: "", panel_glow: true }) });
    expect(next.config.preferred_editor).toBe("nvim");
    expect(next.config.panel_glow).toBe(true);
    expect(next.baseline.preferred_editor).toBe("");
  });
});
