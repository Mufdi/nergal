import type { ScrollOutcome, SearchMatch, SearchResult } from "@/lib/types";
import {
  counterText,
  pickCurrent,
  snapshotUsable,
  stepIndex,
  viewportSegments,
  type FindSnapshot,
  type ViewportSegment,
} from "./findState";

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

interface SearchRequest {
  query: string;
  caseSensitive: boolean;
}

const DEBOUNCE_MS = 150;
const FOCUS_PENDING_MS = 300;

export class FindController {
  private view: FindView = { viewportTop: 0, rows: 0, reflowEpoch: 0, isAltScreen: false };
  private opened = false;
  private query = "";
  private caseSensitive = false;
  private snapshot: FindSnapshot | null = null;
  private scrollStale = false;
  private debounce: ReturnType<typeof setTimeout> | null = null;
  private inFlight: SearchRequest | null = null;
  private queued: SearchRequest | null = null;
  private generation = 0;
  private focusPendingUntil = 0;

  constructor(private readonly deps: FindDeps) {}

  setView(view: FindView): void {
    const wasUsable = this.usable();
    this.view = view;
    if (wasUsable !== this.usable()) this.deps.onChange();
  }

  open(): void {
    if (this.opened) {
      this.requestFocus();
      this.focusInput();
      return;
    }
    this.opened = true;
    this.requestFocus();
    this.deps.onChange();
  }

  close(): void {
    if (!this.opened) return;
    this.opened = false;
    this.query = "";
    this.caseSensitive = false;
    this.discardSearches();
    this.snapshot = null;
    this.scrollStale = false;
    this.focusPendingUntil = 0;
    this.deps.onChange();
  }

  isOpen(): boolean {
    return this.opened;
  }

  setQuery(query: string): void {
    this.query = query;
    this.afterDraftChange();
  }

  isCaseSensitive(): boolean {
    return this.caseSensitive;
  }

  setCaseSensitive(caseSensitive: boolean): void {
    this.caseSensitive = caseSensitive;
    this.afterDraftChange();
  }

  enter(backwards: boolean): void {
    if (!this.opened || this.query === "") return;
    this.clearDebounce();
    const snapshot = this.snapshot;
    const current =
      snapshot !== null &&
      snapshot.query === this.query &&
      snapshot.caseSensitive === this.caseSensitive;
    if (current && this.usable()) {
      this.step(snapshot, backwards ? -1 : 1);
      return;
    }
    const pending = this.queued ?? this.inFlight;
    if (pending && pending.query === this.query && pending.caseSensitive === this.caseSensitive) {
      return;
    }
    this.request({ query: this.query, caseSensitive: this.caseSensitive });
  }

  getSnapshot(): FindSnapshot | null {
    return this.snapshot;
  }

  matches(): SearchMatch[] {
    return this.snapshot?.matches ?? [];
  }

  counter(): string {
    const snapshot = this.snapshot;
    if (!snapshot) return "";
    return counterText({
      query: snapshot.query,
      total: snapshot.matches.length,
      current: snapshot.current,
      truncated: snapshot.truncated,
    });
  }

  segments(): ViewportSegment[] {
    return viewportSegments(this.snapshot, this.view.viewportTop, this.view.rows, this.usable());
  }

  findOwnsFocus(): boolean {
    if (!this.opened) return false;
    return Date.now() < this.focusPendingUntil || this.deps.isBarFocused();
  }

  requestFocus(): void {
    this.focusPendingUntil = Date.now() + FOCUS_PENDING_MS;
  }

  releaseFocus(): void {
    this.focusPendingUntil = 0;
  }

  focusInput(): void {
    this.deps.focusInputElement();
  }

  private usable(): boolean {
    return this.snapshot !== null && !this.scrollStale && snapshotUsable(this.snapshot, this.view);
  }

  private afterDraftChange(): void {
    this.clearDebounce();
    if (this.query === "") {
      this.discardSearches();
      this.snapshot = null;
      this.scrollStale = false;
      this.deps.onChange();
      return;
    }
    this.debounce = setTimeout(() => {
      this.debounce = null;
      this.request({ query: this.query, caseSensitive: this.caseSensitive });
    }, DEBOUNCE_MS);
  }

  private clearDebounce(): void {
    if (this.debounce === null) return;
    clearTimeout(this.debounce);
    this.debounce = null;
  }

  private discardSearches(): void {
    this.clearDebounce();
    this.generation += 1;
    this.inFlight = null;
    this.queued = null;
  }

  private request(request: SearchRequest): void {
    if (this.inFlight) {
      this.queued = request;
      return;
    }
    void this.run(request);
  }

  private async run(request: SearchRequest): Promise<void> {
    const generation = this.generation;
    this.inFlight = request;
    let result: SearchResult | null = null;
    try {
      result = (await this.deps.invoke("terminal_search", {
        sessionId: this.deps.sessionId,
        query: request.query,
        caseSensitive: request.caseSensitive,
      })) as SearchResult;
    } catch {
      result = null;
    }
    if (generation !== this.generation) return;
    this.inFlight = null;
    const queued = this.queued;
    if (queued) {
      this.queued = null;
      void this.run(queued);
      return;
    }
    if (!result || !this.opened || !this.deps.isRegistered()) return;
    const current = pickCurrent(result.matches, this.view.viewportTop, this.view.rows);
    this.snapshot = {
      query: request.query,
      caseSensitive: request.caseSensitive,
      matches: result.matches,
      truncated: result.truncated,
      altScreen: result.altScreen,
      epoch: result.epoch,
      current,
    };
    this.scrollStale = false;
    this.deps.onChange();
    if (result.matches.length > 0) void this.scrollTo(current, false);
  }

  private step(snapshot: FindSnapshot, delta: 1 | -1): void {
    if (snapshot.matches.length === 0) return;
    snapshot.current = stepIndex(snapshot.current, delta, snapshot.matches.length);
    this.deps.onChange();
    void this.scrollTo(snapshot.current, true);
  }

  private async scrollTo(index: number, researchOnStale: boolean): Promise<void> {
    const snapshot = this.snapshot;
    const row = snapshot?.matches[index]?.segments[0]?.stableRow;
    if (!snapshot || row === undefined) return;
    const generation = this.generation;
    let outcome: ScrollOutcome;
    try {
      outcome = (await this.deps.invoke("terminal_scroll_to_row", {
        sessionId: this.deps.sessionId,
        stableRow: row,
        epoch: snapshot.epoch,
      })) as ScrollOutcome;
    } catch {
      return;
    }
    if (generation !== this.generation || snapshot !== this.snapshot) return;
    if (outcome === "stale") {
      this.scrollStale = true;
      this.deps.onChange();
      if (researchOnStale) {
        this.request({ query: this.query, caseSensitive: this.caseSensitive });
      }
      return;
    }
    if (outcome === "unavailable") this.deps.onChange();
  }
}
