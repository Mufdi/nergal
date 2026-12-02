export interface RestoreFocusDeps {
  setZone(zone: "terminal"): void;
  focusSession(sessionId: string): void;
  dialogOpen(): boolean;
}

export interface RestoreFocusClaim {
  arm(sessionId: string): void;
  terminalReady(sessionId: string): void;
  cancel(): void;
  isArmed(): boolean;
}

export function createRestoreFocusClaim(_deps: RestoreFocusDeps): RestoreFocusClaim {
  return { arm() {}, terminalReady() {}, cancel() {}, isArmed: () => false };
}
