import type { BrowserColorScheme, BrowserTab } from "@/stores/browser";

export function BrowserIframeView({
  tab,
  colorScheme,
}: {
  tab: BrowserTab;
  colorScheme: BrowserColorScheme;
}) {
  return (
    <iframe
      key={tab.reloadKey}
      src={
        tab.cacheBust > 0
          ? `${tab.url}${tab.url.includes("?") ? "&" : "?"}_cb=${tab.cacheBust}`
          : tab.url
      }
      sandbox="allow-scripts allow-same-origin allow-forms allow-popups allow-modals"
      referrerPolicy="no-referrer"
      className="absolute inset-0 h-full w-full border-0 bg-white"
      style={{ colorScheme }}
      title={`Live preview: ${tab.label}`}
      /// Cross-origin iframes capture keyboard focus on click, so
      /// parent-window shortcuts (Ctrl+L focus URL bar, leader 0
      /// toggle floating, Ctrl+K palette) stop firing while the user
      /// is interacting inside the page. Blurring on mouseleave
      /// returns focus to the parent the moment the user moves
      /// toward the toolbar — the natural motion for invoking a
      /// shortcut. Click-to-interact still works (re-focuses on
      /// click).
      onMouseLeave={(e) => {
        if (document.activeElement === e.currentTarget) {
          e.currentTarget.blur();
          // Re-focus the BrowserHost wrapper so focus lands on a
          // parent-document element instead of orphaning to <body>
          // when the iframe blurs. Moving focus off the iframe
          // also unregisters the focus-gated OS-globals (see
          // BrowserHost.tsx) — intended: from the toolbar, Ctrl+Tab
          // / Ctrl+W should drive the right-panel tabs, not the
          // browser's internal ones.
          const host = e.currentTarget.closest(
            "[data-browser-host]",
          ) as HTMLElement | null;
          host?.focus({ preventScroll: true });
        }
      }}
    />
  );
}
