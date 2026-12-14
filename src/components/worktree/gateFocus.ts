export function handBackToTerminal(change: { previous: number; count: number; gateFocused: boolean }): boolean {
  return change.count === 0 && change.previous > 0 && change.gateFocused;
}
