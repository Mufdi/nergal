import { deepEqual, pendingSaves } from "@/lib/configMerge";
import { invoke } from "@/lib/tauri";
import type { Config } from "@/lib/types";
import { configAtom } from "@/stores/config";
import { appStore } from "@/stores/jotaiStore";

/// For a key that changes faster than a save round trip: one write in flight, the newest value
/// next, so writes cannot land out of order.
export function saveConfigKey<K extends keyof Config>(key: K, value: Config[K]): void {
  const save = pendingSaves.get(key);
  if (save) save.next = { value };
  else send(key, value);
}

function send(key: keyof Config, value: unknown): void {
  pendingSaves.set(key, { sent: value, ownEchoed: false });
  const settle = (failed: boolean) => {
    const save = pendingSaves.get(key);
    pendingSaves.delete(key);
    if (!save) return;
    if (save.next) return send(key, save.next.value);
    // A write seen after ours is newer and was held back. Without our echo, what was seen may be older.
    const newer = save.latest && (failed || (save.ownEchoed && !deepEqual(save.latest.value, value)));
    if (newer) appStore.set(configAtom, (cfg) => ({ ...cfg, [key]: save.latest?.value }));
  };
  invoke("save_config", { config: { [key]: value } }).then(
    () => settle(false),
    (err) => {
      console.error(`[config] persisting ${key} failed:`, err);
      settle(true);
    },
  );
}
