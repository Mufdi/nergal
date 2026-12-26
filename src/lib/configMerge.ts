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

export function deepEqual(a: unknown, b: unknown): boolean {
  if (Object.is(a, b)) return true;
  if (typeof a !== "object" || typeof b !== "object" || a === null || b === null) return false;
  if (Array.isArray(a) !== Array.isArray(b)) return false;
  const ka = Object.keys(a);
  const kb = Object.keys(b);
  if (ka.length !== kb.length) return false;
  return ka.every(
    (k) => Object.prototype.hasOwnProperty.call(b, k) && deepEqual((a as Record<string, unknown>)[k], (b as Record<string, unknown>)[k]),
  );
}

function configRecord(c: Config): Record<string, unknown> {
  return c as unknown as Record<string, unknown>;
}

export function mergeConfigChange(current: Config, baseline: Config, disk: Config): Config {
  const merged: Record<string, unknown> = { ...configRecord(current) };
  for (const key of Object.keys(configRecord(disk))) {
    if (!deepEqual(configRecord(disk)[key], configRecord(baseline)[key])) {
      merged[key] = configRecord(disk)[key];
    }
  }
  return merged as unknown as Config;
}

export function changedConfigKeys(current: Config, baseline: Config): Partial<Config> {
  const changed: Record<string, unknown> = {};
  for (const [key, value] of Object.entries(configRecord(current))) {
    if (!deepEqual(value, configRecord(baseline)[key])) changed[key] = value;
  }
  return changed as Partial<Config>;
}

export function shouldApplyRev(lastRev: number | null, rev: number): boolean {
  return lastRev === null || rev > lastRev;
}

interface PendingSave {
  sent: unknown;
  ownEchoed: boolean;
  latest?: { value: unknown };
  next?: { value: unknown };
}

/// Keys with an unanswered save (lib/configSave.ts). Until it answers, a `config:changed` may be
/// the echo of an older save of ours, so it must not replace the newer local value.
export const pendingSaves = new Map<keyof Config, PendingSave>();

function holdPendingKeys(merged: Config, current: Config, disk: Config): Config {
  const held: Record<string, unknown> = { ...configRecord(merged) };
  for (const [key, save] of pendingSaves) {
    const value = configRecord(disk)[key];
    save.latest = { value };
    save.ownEchoed ||= deepEqual(value, save.sent);
    held[key] = configRecord(current)[key];
  }
  return held as unknown as Config;
}

export function applyConfigUpdate(state: ConfigSyncState, update: ConfigUpdate): ConfigSyncState {
  if (!shouldApplyRev(state.rev, update.rev)) return state;
  return {
    config: holdPendingKeys(mergeConfigChange(state.config, state.baseline, update.config), state.config, update.config),
    baseline: update.config,
    rev: update.rev,
    loaded: true,
  };
}
