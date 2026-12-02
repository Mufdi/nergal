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

export function createRestoreFocusClaim(deps: RestoreFocusDeps): RestoreFocusClaim {
  let target: string | null = null;
  return {
    arm(sessionId) {
      target = sessionId;
    },
    terminalReady(sessionId) {
      if (target === null || target !== sessionId) return;
      target = null;
      if (deps.dialogOpen()) return;
      deps.setZone("terminal");
      deps.focusSession(sessionId);
    },
    cancel() {
      target = null;
    },
    isArmed: () => target !== null,
  };
}
