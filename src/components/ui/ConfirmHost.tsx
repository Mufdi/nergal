import { useEffect, useMemo, useState, useSyncExternalStore } from "react";
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { Kbd } from "@/components/ui/kbd";
import {
  confirmKeyAction,
  confirmLocked,
  getActiveConfirm,
  resolveConfirm,
  subscribeConfirm,
} from "@/lib/confirm";

/// Single mounted host that renders `confirm()` requests as a Base UI dialog
/// matching the branch-rename mini-modal (iconless, `Kbd` chips in the footer
/// buttons). One instance lives in Workspace; `@/lib/confirm` drives it.
///
/// Keyboard: Esc cancels, Enter confirms — both handled at the dialog level
/// (Enter via the content-level `onKeyDownCapture`, Esc via Base UI). Initial
/// focus goes to the dialog container (not a button): with no button focused,
/// arrow keys can't land a ring on Cancel while the `Kbd` chip says Enter
/// confirms, so Enter is unambiguously the proposed (destructive) action. The
/// `Kbd` chips (esc / enter) are the affordance.
///
/// `opts.enterConfirms === false` (external-input confirmations: agent action,
/// deep link, free mode) flips this: Enter cancels and Ctrl+Enter proceeds, so
/// the confirm button carries a `ctrl+enter` chip. Keyboard confirms wait for
/// the same lock as the button.
export function ConfirmHost() {
  const active = useSyncExternalStore(
    subscribeConfirm,
    getActiveConfirm,
    getActiveConfirm,
  );

  useEffect(() => {
    if (!active) return;
    const raf = requestAnimationFrame(() => {
      // Focus the popup itself, not a footer button — the last mounted
      // dialog-content is this confirm (portaled last while active is truthy).
      const nodes = document.querySelectorAll<HTMLElement>('[data-slot="dialog-content"]');
      nodes[nodes.length - 1]?.focus();
    });
    return () => cancelAnimationFrame(raf);
  }, [active]);

  // Derived during render so the first painted frame of every dialog, including the next one
  // of the queue, already has Allow locked.
  const shownAt = useMemo(() => Date.now(), [active]);
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!active) return;
    const timer = window.setInterval(() => setNow(Date.now()), 100);
    return () => window.clearInterval(timer);
  }, [active]);

  const opts = active?.opts;
  const destructive = opts?.destructive ?? false;

  return (
    <Dialog
      open={!!active}
      onOpenChange={(open) => {
        if (!open) resolveConfirm(false);
      }}
    >
      {opts && (
        <DialogContent
          showCloseButton={false}
          tabIndex={-1}
          data-nergal-overlay=""
          className="max-w-sm"
          onKeyDownCapture={(e) => {
            // Capture phase so Enter confirms even though focus rests on Cancel:
            // we stop the event before it reaches the button, so the button's
            // native Enter-activation (which would cancel) never fires. Without
            // this, keyboard Enter cancels while only a mouse click could confirm.
            const enter = e.code
              ? e.code === "Enter" || e.code === "NumpadEnter"
              : e.key === "Enter";
            if (!enter) return;
            e.preventDefault();
            e.stopPropagation();
            const action = confirmKeyAction(opts, e.ctrlKey, confirmLocked(opts, shownAt, Date.now()));
            if (action !== "none") resolveConfirm(action === "confirm");
          }}
        >
          <DialogHeader>
            <DialogTitle>{opts.title}</DialogTitle>
          </DialogHeader>
          {opts.body && (
            <div
              className="max-h-[50vh] overflow-y-auto text-[12px] leading-relaxed text-muted-foreground"
              // Body is HTML by contract; callers escape user-controlled input
              // via @/lib/escapeHtml (see ConfirmOptions.body in @/lib/confirm).
              dangerouslySetInnerHTML={{ __html: opts.body }}
            />
          )}
          <DialogFooter className="flex-nowrap gap-1.5">
            <Button
              size="sm"
              variant="secondary"
              // The `Kbd` chips (esc/enter) ARE the affordance; keyboard uses
              // dialog-level Enter/Esc, never a Tab-to-button. Suppress BOTH
              // focus-visible ring AND border so no button ever shows a
              // highlight, even when Base UI reclaims focus onto one at open.
              // `border-transparent` is load-bearing: killing only the ring
              // left the base `focus-visible:border-ring` visible (BUG-25).
              className="focus-visible:ring-0 focus-visible:border-transparent"
              onClick={() => resolveConfirm(false)}
            >
              {opts.cancelLabel ?? "Cancel"}
              <Kbd keys="esc" className="ml-1.5" />
              {opts.enterConfirms === false && <Kbd keys="enter" className="ml-1" />}
            </Button>
            <Button
              size="sm"
              variant={destructive ? "destructive" : "default"}
              className="focus-visible:ring-0 focus-visible:border-transparent"
              disabled={confirmLocked(opts, shownAt, now)}
              onClick={() => resolveConfirm(true)}
            >
              {opts.confirmLabel ?? "Confirm"}
              <Kbd
                keys={opts.enterConfirms === false ? "ctrl+enter" : "enter"}
                tone={destructive ? "subtle" : "onPrimary"}
                className="ml-1.5"
              />
            </Button>
          </DialogFooter>
        </DialogContent>
      )}
    </Dialog>
  );
}
