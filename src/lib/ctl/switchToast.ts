export interface SwitchChangedEvent {
  caller_label: string;
  enabled: boolean;
  free_mode: boolean;
  was_enabled: boolean;
  was_free_mode: boolean;
}

export function switchChangedMessage(event: SwitchChangedEvent): string {
  const wasFree = event.was_enabled && event.was_free_mode;
  const isFree = event.enabled && event.free_mode;
  if (event.was_enabled && !event.enabled) return "Agent control disabled";
  if (!event.was_enabled && event.enabled) {
    return isFree ? "Agent control and free mode enabled" : "Agent control enabled";
  }
  if (isFree !== wasFree) return isFree ? "Free mode enabled" : "Free mode disabled";
  return "Agent control changed";
}
