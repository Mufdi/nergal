/// Lets a module that stores/shortcuts imports name a binding without importing it back.
let reader: (actionId: string) => string | null = () => null;

export function provideShortcutHints(next: (actionId: string) => string | null): void {
  reader = next;
}

export function readShortcutHint(actionId: string): string | null {
  return reader(actionId);
}
