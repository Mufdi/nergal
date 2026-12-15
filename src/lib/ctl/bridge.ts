import type { getDefaultStore } from "jotai";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { invoke, listen } from "@/lib/tauri";
import { confirm } from "@/lib/confirm";
import { escapeHtml } from "@/lib/escapeHtml";
import { workspacesHydratedAtom } from "@/stores/workspace";
import { ctlHandlers } from "./handlers";
import { shouldReportReady } from "./ready";
import { applyDomainChanged } from "./domainRefreshRunner";
import type { DomainChangedEvent } from "./domainRefresh";
import { runCtlRequest, type CtlRequest } from "./runRequest";

type Store = ReturnType<typeof getDefaultStore>;

const CONFIRM_ALLOW_DELAY_MS = 700;

interface CtlConfirmPayload {
  id: string;
  caller_label: string;
  command: string;
  args_pretty: string;
  why: string;
  details?: { label: string; value: string; block?: boolean }[];
}

export function confirmBody(payload: CtlConfirmPayload): string {
  return [
    `<p><strong>${escapeHtml(payload.caller_label)}</strong> wants to run <code>${escapeHtml(payload.command)}</code></p>`,
    ...(payload.details ?? []).map((line) =>
      line.block
        ? `<p><strong>${escapeHtml(line.label)}:</strong></p><pre class="max-h-64 overflow-y-auto whitespace-pre-wrap break-all">${escapeHtml(line.value)}</pre>`
        : `<p><strong>${escapeHtml(line.label)}:</strong> ${escapeHtml(line.value)}</p>`,
    ),
    payload.args_pretty ? `<pre class="whitespace-pre-wrap break-all">${escapeHtml(payload.args_pretty)}</pre>` : "",
    ...payload.why.split("\n").map((line) => `<p>${escapeHtml(line)}</p>`),
  ].join("");
}

export async function setupCtlBridge(store: Store): Promise<UnlistenFn[]> {
  const dialogs = new Map<string, AbortController>();
  const unlisteners: UnlistenFn[] = [];

  unlisteners.push(
    await listen<CtlRequest>("ctl:request", (req) => {
      void runCtlRequest(ctlHandlers, req).then((reply) =>
        invoke("ctl_respond", { id: req.id, reply }).catch((err) => console.warn("[ctl] respond failed:", err)),
      );
    }),
  );

  unlisteners.push(
    await listen<DomainChangedEvent>("ctl:domain-changed", (event) => {
      void applyDomainChanged(store, event);
    }),
  );

  unlisteners.push(
    await listen<CtlConfirmPayload>("ctl:confirm", (payload) => {
      const controller = new AbortController();
      dialogs.set(payload.id, controller);
      void confirm({
        title: "Allow agent action?",
        body: confirmBody(payload),
        confirmLabel: "Allow",
        cancelLabel: "Deny",
        kind: "warning",
        destructive: true,
        enterConfirms: false,
        confirmDelayMs: CONFIRM_ALLOW_DELAY_MS,
        signal: controller.signal,
      })
        .then((allow) => {
          dialogs.delete(payload.id);
          if (controller.signal.aborted) return;
          return invoke("ctl_respond", { id: payload.id, reply: { allow } });
        })
        .catch((err) => console.warn("[ctl] confirm reply failed:", err));
    }),
  );

  unlisteners.push(
    await listen<{ id: string }>("ctl:confirm-cancel", ({ id }) => {
      dialogs.get(id)?.abort();
      dialogs.delete(id);
    }),
  );

  let reported = false;
  const reportReady = () => {
    if (reported || !shouldReportReady(true, store.get(workspacesHydratedAtom))) return;
    reported = true;
    invoke("ctl_frontend_ready", { bootId: crypto.randomUUID() }).catch((err) =>
      console.warn("[ctl] frontend ready failed:", err),
    );
  };
  reportReady();
  unlisteners.push(store.sub(workspacesHydratedAtom, reportReady));

  return unlisteners;
}
