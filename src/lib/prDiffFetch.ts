import { invoke } from "@/lib/tauri";

const inFlight = new Map<string, Promise<string>>();

/// Opening a pull request while the list still prefetches it joins that request.
export function fetchPrDiff(workspaceId: string, prNumber: number): Promise<string> {
  const key = `${workspaceId}:${prNumber}`;
  const running = inFlight.get(key);
  if (running) return running;
  const request = invoke<string>("get_pr_diff", { workspaceId, prNumber }).finally(() => inFlight.delete(key));
  inFlight.set(key, request);
  return request;
}
