export function paletteEnterAction<T>(armed: boolean, run: () => T): T | undefined {
  return armed ? run() : undefined;
}
