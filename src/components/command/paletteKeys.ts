export function paletteEnterAction<T>(armed: boolean, run: () => T): T | undefined {
  return armed ? run() : undefined;
}

export type PaletteKeyAction = "close" | "down" | "up" | "run" | "ignore";

export function paletteKeyAction(key: string, _armed: boolean): PaletteKeyAction {
  switch (key) {
    case "Escape":
      return "close";
    case "ArrowDown":
      return "down";
    case "ArrowUp":
      return "up";
    case "Enter":
      return "run";
    default:
      return "ignore";
  }
}

export function paletteInputTakesFocus(_open: boolean, _armed: boolean): boolean {
  return false;
}
