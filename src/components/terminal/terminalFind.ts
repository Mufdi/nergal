import type { SearchMatch } from "@/lib/types";
import type { FindSnapshot, ViewportSegment } from "./findState";

export interface FindView {
  viewportTop: number;
  rows: number;
  reflowEpoch: number;
  isAltScreen: boolean;
}

export interface FindDeps {
  sessionId: string;
  invoke(command: string, args: Record<string, unknown>): Promise<unknown>;
  isBarFocused(): boolean;
  isRegistered(): boolean;
  onChange(): void;
  focusInputElement(): void;
}

export class FindController {
  constructor(_deps: FindDeps) {}

  setView(_view: FindView): void {}
  open(): void {}
  close(): void {}
  isOpen(): boolean {
    return false;
  }
  setQuery(_query: string): void {}
  setCaseSensitive(_caseSensitive: boolean): void {}
  enter(_backwards: boolean): void {}
  getSnapshot(): FindSnapshot | null {
    return null;
  }
  matches(): SearchMatch[] {
    return [];
  }
  counter(): string {
    return "";
  }
  segments(): ViewportSegment[] {
    return [];
  }
  findOwnsFocus(): boolean {
    return false;
  }
  requestFocus(): void {}
  releaseFocus(): void {}
  focusInput(): void {}
}
