import { describe, expect, it, vi } from "vitest";
import { staleChildren } from "./staleChildren";
import { pageFocusTiming } from "./pageFocus";
import { clearLeaderOrigin, noteLeaderStartedFromPage, refocusAfterLeaderAbort } from "./leaderRefocus";
import {
  DOWNLOAD_NOTICE,
  FALLBACK_NOTICE,
  interceptRejectionNotice,
  isPolicyDenied,
  policyDeniedNotice,
  tabTooltip,
} from "./notices";

describe("staleChildren", () => {
  it("Blank tab owns no webview: a tab that navigated to about:blank is closed in the backend", () => {
    const out = staleChildren(["bt-1", "bt-2"], new Set(["bt-2"]), new Set(["bt-1", "bt-2"]));
    expect(out).toEqual({ close: ["bt-1"], drop: [] });
  });

  it("a record whose tab is gone is dropped without a second close", () => {
    const out = staleChildren(["bt-1"], new Set(), new Set(["bt-2"]));
    expect(out).toEqual({ close: [], drop: ["bt-1"] });
  });

  it("known tabs are untouched", () => {
    expect(staleChildren(["bt-1"], new Set(["bt-1"]), new Set(["bt-1"]))).toEqual({ close: [], drop: [] });
  });
});

describe("pageFocusTiming", () => {
  it("Activating a tab focuses its page: an already shown page is focused now", () => {
    expect(pageFocusTiming({ lastKey: "true|false|0,0,10,10", busy: false })).toBe("now");
  });

  it("a hidden, busy or unknown page waits for its next show", () => {
    expect(pageFocusTiming({ lastKey: "false|false|0,0,10,10", busy: false })).toBe("pending");
    expect(pageFocusTiming({ lastKey: "true|false|0,0,10,10", busy: true })).toBe("pending");
    expect(pageFocusTiming(undefined)).toBe("pending");
  });
});

describe("leader refocus", () => {
  it("Leader then Esc returns focus to the page that started it, once", () => {
    const focus = vi.fn();
    noteLeaderStartedFromPage("bt-1");
    refocusAfterLeaderAbort(focus);
    refocusAfterLeaderAbort(focus);
    expect(focus).toHaveBeenCalledTimes(1);
    expect(focus).toHaveBeenCalledWith("bt-1");
  });

  it("a leader that started elsewhere or already ended does not focus a page", () => {
    const focus = vi.fn();
    noteLeaderStartedFromPage(null);
    refocusAfterLeaderAbort(focus);
    noteLeaderStartedFromPage("bt-1");
    clearLeaderOrigin();
    refocusAfterLeaderAbort(focus);
    expect(focus).not.toHaveBeenCalled();
  });
});

describe("notices", () => {
  it("uses the exact spec strings", () => {
    expect(FALLBACK_NOTICE).toBe("Browser engine unavailable for this tab, using the basic view");
    expect(DOWNLOAD_NOTICE).toBe("Downloads are not supported in the browser panel");
  });

  it("recognises the policy_denied prefix in strings and Errors only", () => {
    expect(isPolicyDenied("policy_denied: app origin")).toBe(true);
    expect(isPolicyDenied(new Error("policy_denied: file scheme"))).toBe(true);
    expect(isPolicyDenied("could not create the view")).toBe(false);
    expect(policyDeniedNotice("policy_denied: app origin")).toContain("app origin");
  });

  it("names the chords the backend could not intercept", () => {
    const err = "key codes a browser page cannot report, so their chords are not intercepted: IntlYen, Lang1";
    expect(interceptRejectionNotice(err)).toBe(
      "Some shortcuts will not work while a page has focus: IntlYen, Lang1",
    );
  });

  it("Title updates the tab label: the tooltip shows the title, then the URL", () => {
    expect(tabTooltip({ title: "Example Domain", url: "https://example.com/" })).toBe("Example Domain");
    expect(tabTooltip({ title: "  ", url: "https://example.com/" })).toBe("https://example.com/");
    expect(tabTooltip({ url: "https://example.com/" })).toBe("https://example.com/");
  });
});
