import { useEffect, useRef, useState } from "react";
import { useSetAtom } from "jotai";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { Kbd } from "@/components/ui/kbd";
import { invoke } from "@/lib/tauri";
import {
  canConfigureTargets,
  hooksDialogDescription,
  hooksDialogTargets,
  runHooksConfigure,
  setupSuccessDescription,
  succeededTargets,
  type HooksCommand,
  type HooksTarget,
  type TargetResults,
} from "@/lib/hooksSetup";
import type { CodexHooksStatus, HooksStatus } from "@/lib/types";
import { toastsAtom } from "@/stores/toast";
import { offerOnboarding } from "@/stores/onboarding";

const IDLE_RESULTS: TargetResults = { claude: { status: "idle" }, codex: { status: "idle" } };

export function HooksSetupDialog() {
  const setToasts = useSetAtom(toastsAtom);
  const [targets, setTargets] = useState<HooksTarget[]>([]);
  const [results, setResults] = useState<TargetResults>(IDLE_RESULTS);
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const contentRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let cancelled = false;
    Promise.allSettled([
      invoke<HooksStatus>("setup_hooks_status"),
      invoke<CodexHooksStatus>("setup_codex_hooks_status"),
    ]).then(([claude, codex]) => {
      if (cancelled) return;
      if (claude.status === "rejected") console.warn("setup_hooks_status failed", claude.reason);
      if (codex.status === "rejected") console.warn("setup_codex_hooks_status failed", codex.reason);
      const found = hooksDialogTargets(
        claude.status === "fulfilled" ? claude.value : null,
        codex.status === "fulfilled" ? codex.value : null,
      );
      setTargets(found);
      setOpen(found.length > 0);
    });
    return () => {
      cancelled = true;
    };
  }, []);

  function close() {
    setOpen(false);
    offerOnboarding();
  }

  function handleSkip() {
    if (busy) return;
    close();
  }

  async function handleConfigure() {
    setBusy(true);
    try {
      const outcome = await runHooksConfigure(targets, results, (command: HooksCommand) =>
        invoke(command),
      );
      setResults(outcome.results);
      if (outcome.done) close();
      const newlyOk = succeededTargets(outcome.results).filter(
        (id) => results[id].status !== "ok",
      );
      if (newlyOk.length > 0) {
        setToasts({
          message: outcome.done ? "Hooks configured" : "Some hooks configured",
          description: setupSuccessDescription(newlyOk),
          type: "success",
        });
      }
    } finally {
      setBusy(false);
    }
  }

  if (targets.length === 0) return null;

  const configurable = canConfigureTargets(targets, results);
  const title = `Connect Nergal to ${targets.map((t) => t.title).join(" and ")}`;

  return (
    <Dialog open={open} onOpenChange={(o) => !o && handleSkip()}>
      <DialogContent
        ref={contentRef}
        // Base UI otherwise focuses the first button (Skip) on open, so a bare
        // Enter would skip instead of configure.
        initialFocus={contentRef}
        showCloseButton={false}
        tabIndex={-1}
        className="sm:max-w-xl overflow-hidden"
        onKeyDownCapture={(e) => {
          if (e.target instanceof HTMLButtonElement) return;
          if (e.key === "Enter") {
            e.preventDefault();
            e.stopPropagation();
            if (configurable && !busy) void handleConfigure();
          }
        }}
      >
        <DialogHeader>
          <DialogTitle>{title}</DialogTitle>
          <DialogDescription className="break-words">
            {hooksDialogDescription(targets)}
          </DialogDescription>
        </DialogHeader>

        <div className="grid gap-3 py-2">
          {targets.map((target) => {
            const result = results[target.id];
            return (
              <div key={target.id} className="grid gap-1">
                <p className="text-xs text-muted-foreground break-words">
                  {target.title} hooks {target.runnable ? "will" : "would"} be added to{" "}
                  <code className="text-foreground">{target.path}</code>. A backup is saved as{" "}
                  <code className="text-foreground">{target.backupName}</code>.
                </p>
                {target.error && (
                  <p role="alert" className="text-xs text-destructive break-words">
                    {target.error}
                  </p>
                )}
                {result.status === "ok" && (
                  <p className="text-xs text-foreground">{target.title} hooks configured.</p>
                )}
                {result.status === "error" && (
                  <p role="alert" className="text-xs text-destructive break-words">
                    {result.message}
                  </p>
                )}
              </div>
            );
          })}
          {targets.some((t) => !t.runnable && t.error === null) && (
            <p className="text-xs text-foreground break-words">
              <code>nergal</code> is not on your PATH (typical for AppImage installs), so the hooks
              could not run. Install the .deb or add <code>nergal</code> to your PATH, then
              relaunch.
            </p>
          )}
        </div>

        <DialogFooter className="flex-nowrap gap-1.5">
          <Button
            variant="secondary"
            className="focus-visible:ring-0 focus-visible:border-transparent"
            onClick={handleSkip}
            disabled={busy}
          >
            Skip <Kbd keys="esc" className="ml-1.5" />
          </Button>
          <Button
            className="focus-visible:ring-0 focus-visible:border-transparent"
            onClick={() => void handleConfigure()}
            disabled={busy || !configurable}
          >
            {busy ? "Configuring…" : "Configure"}
            {configurable && <Kbd keys="enter" tone="onPrimary" className="ml-1.5" />}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
