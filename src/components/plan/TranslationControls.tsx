import { useSetAtom } from "jotai";
import { Languages } from "lucide-react";
import { PulseDots } from "@/components/ui/PulseDots";
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from "@/components/ui/tooltip";
import { useShortcutHints } from "@/hooks/useShortcutHints";
import type { TranslationView } from "@/hooks/useTranslation";
import { withHint } from "@/lib/shortcutHint";
import { settingsOpenAtom, settingsSectionRequestAtom } from "@/stores/config";
import { translationLanguageRequestAtom, type TranslationError } from "@/stores/markdownTranslation";

export const TRANSLATED_REASON = "Show the original to annotate.";

export function TranslateButton({ view }: { view: TranslationView }) {
  const { hint } = useShortcutHints();
  if (!view.available) return null;
  const pressed = view.current?.phase === "shown";
  return (
    <TooltipProvider delay={0}>
      <Tooltip>
        <TooltipTrigger
          render={
            <button
              ref={view.buttonRef}
              type="button"
              onClick={view.press}
              aria-label="Translate"
              aria-pressed={pressed}
              className={`flex size-5 shrink-0 items-center justify-center rounded transition-colors focus:outline-none focus:ring-1 focus:ring-inset focus:ring-ring ${
                pressed
                  ? "bg-secondary text-foreground"
                  : "text-muted-foreground hover:bg-secondary hover:text-foreground"
              }`}
            />
          }
        >
          <Languages size={12} />
        </TooltipTrigger>
        <TooltipContent side="bottom" className="text-[10px]">
          {withHint("Translate with your AI summaries model", hint("toggle-translation"))}
        </TooltipContent>
      </Tooltip>
    </TooltipProvider>
  );
}

const SETTINGS_ERRORS = new Set(["off", "project_off", "needs_tool_free", "not_configured", "bad_language"]);

const ERROR_TEXT: Record<string, string> = {
  off: "Translation uses the AI summaries model, and AI summaries are off.",
  project_off: "AI summaries are disabled for this project.",
  needs_tool_free: "Translation needs Claude Code or an API key. Set the summary command to claude in Settings.",
  not_configured: "The AI summaries model is not fully set up.",
  bad_language: "The translation language in Settings is not valid.",
  no_session: "This session is not available.",
  busy: "Other AI calls are still running. Press translate to retry.",
  timeout: "The model took too long. Press translate to retry.",
  bad_answer: "The model did not return a usable translation.",
  nothing: "Nothing to translate in this document.",
  too_long: "This document is too long to translate.",
  unreadable: "This document could not be read for translation.",
};

function errorText({ code, message, rejected, total }: TranslationError): string {
  if (code === "rejected") {
    return `${rejected} of ${total} passages could not be translated. Press translate to retry them.`;
  }
  return ERROR_TEXT[code] ?? `Translation failed: ${message ?? code}`;
}

const noticeButton =
  "rounded border border-current/40 px-1.5 py-0.5 hover:bg-current/10 focus:outline-none focus:ring-1 focus:ring-inset focus:ring-current";

export function TranslationNotice({ view }: { view: TranslationView }) {
  const setSettingsOpen = useSetAtom(settingsOpenAtom);
  const requestSection = useSetAtom(settingsSectionRequestAtom);
  const requestLanguage = useSetAtom(translationLanguageRequestAtom);
  if (!view.available) return null;

  const entry = view.entry?.phase === "changed" ? view.entry : view.current;
  let text: string | null = null;
  if (entry?.phase === "running") {
    text = entry.total > 1 ? `Translating… ${entry.done} of ${entry.total}` : "Translating…";
  } else if (entry?.phase === "shown") text = `AI translation (${entry.language})`;
  else if (entry?.phase === "ready") text = "Translation ready. Press translate to show it.";
  else if (entry?.phase === "changed") text = "The document changed. Showing the original.";
  else if (entry?.phase === "failed") text = errorText(entry.error);

  function changeLanguage() {
    requestLanguage(true);
    openSettings();
  }

  function openSettings() {
    requestSection("ai-model");
    setSettingsOpen(true);
  }

  return (
    <div
      ref={view.noticeRef}
      role="status"
      className={
        text
          ? "flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-border/50 bg-secondary/40 px-3 py-1 text-[10px] text-foreground [overflow-wrap:anywhere]"
          : undefined
      }
    >
      {text && (
        <>
          <span className="flex min-w-0 items-center gap-1.5">
            {entry?.phase === "running" && <PulseDots />}
            <span>{text}</span>
          </span>
          <span className="flex gap-1">
            {entry?.phase === "running" && (
              <button type="button" className={noticeButton} onClick={view.cancel}>
                Cancel
              </button>
            )}
            {entry?.phase === "shown" && (
              <button type="button" className={noticeButton} onClick={changeLanguage}>
                Change language
              </button>
            )}
            {entry?.phase === "failed" && SETTINGS_ERRORS.has(entry.error.code) && (
              <button type="button" className={noticeButton} onClick={entry.error.code === "bad_language" ? changeLanguage : openSettings}>
                Open Settings
              </button>
            )}
            {(entry?.phase === "failed" || entry?.phase === "changed") && (
              <button type="button" className={noticeButton} onClick={view.cancel}>
                Dismiss
              </button>
            )}
          </span>
        </>
      )}
    </div>
  );
}
