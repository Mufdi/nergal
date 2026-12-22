export function paletteEnterAction<T>(armed: boolean, run: () => T): T | undefined {
  return armed ? run() : undefined;
}

export type PaletteKeyAction = "close" | "down" | "up" | "run" | "ignore";

export function paletteKeyAction(key: string, armed: boolean): PaletteKeyAction {
  if (!armed) return key === "Escape" ? "close" : "ignore";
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

export function paletteInputTakesFocus(open: boolean, armed: boolean): boolean {
  return open && armed;
}
