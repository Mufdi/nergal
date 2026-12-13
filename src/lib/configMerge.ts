import type { Config } from "@/lib/types";

export interface ConfigSyncState {
  config: Config;
  baseline: Config;
  rev: number | null;
  loaded: boolean;
}

export interface ConfigUpdate {
  rev: number;
  config: Config;
}

export function mergeConfigChange(_current: Config, _baseline: Config, _disk: Config): Config {
  throw new Error("not implemented");
}

export function changedConfigKeys(_current: Config, _baseline: Config): Partial<Config> {
  throw new Error("not implemented");
}

export function shouldApplyRev(_lastRev: number | null, _rev: number): boolean {
  throw new Error("not implemented");
}

export function applyConfigUpdate(_state: ConfigSyncState, _update: ConfigUpdate): ConfigSyncState {
  throw new Error("not implemented");
}
