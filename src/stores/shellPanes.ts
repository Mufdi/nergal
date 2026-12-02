let disposer: ((shellId: string) => void) | null = null;

export function setShellDisposer(fn: ((shellId: string) => void) | null): void {
  disposer = fn;
}

export function disposeShells(_shellIds: string[]): void {
  void disposer;
}
