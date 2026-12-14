export function handBackToTerminal(change: { previous: number; count: number; gateFocused: boolean }): boolean {
  return change.count === 0 && change.previous > 0 && change.gateFocused;
}

export function gateQueueChange(change: { previous: number; count: number; gateFocused: boolean }): {
  focusTerminal: boolean;
  releaseGate: boolean;
} {
  return { focusTerminal: handBackToTerminal(change), releaseGate: change.count === 0 };
}
